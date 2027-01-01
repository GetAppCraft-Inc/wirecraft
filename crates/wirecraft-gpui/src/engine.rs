//! Everything behind the interface: the proxy, its certificate authority, the captured flows and the settings.
//! No GPUI in here. Methods marked "blocking" run programs or read files; call them off the main thread.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures::channel::mpsc;
use parking_lot::RwLock;
use tokio::sync::broadcast::error::RecvError;
use wirecraft_backend::settings::Settings;
use wirecraft_backend::{charles, har, sysproxy, system};
use wirecraft_core::store::Headers;
use wirecraft_core::{CaInfo, CertAuthority, InterceptConfig, Proxy, ProxyOptions, Rules, Schemas, Store, StoreEvent};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_FLOWS: usize = 200_000;

pub type R<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// A batch of store changes, at most one upsert per flow.
pub enum Feed {
    Events(Vec<StoreEvent>),
    /// The feed fell behind: read every summary again.
    Resync,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProxyStatus {
    pub addr: Option<SocketAddr>,
    pub port: u16,
    pub listen_all: bool,
    pub error: Option<String>,
}

impl ProxyStatus {
    pub fn running(&self) -> bool {
        self.addr.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    /// Unix epoch, milliseconds.
    pub modified: f64,
}

pub struct Engine {
    rt: tokio::runtime::Runtime,
    pub store: Arc<Store>,
    pub breaks: Arc<wirecraft_core::Breaks>,
    rules: wirecraft_core::rules::SharedRules,
    ca: RwLock<Arc<CertAuthority>>,
    proxy: RwLock<Option<Arc<Proxy>>>,
    proxy_error: RwLock<Option<String>>,
    settings: RwLock<Settings>,
    schemas: RwLock<Arc<Schemas>>,
    /// True when WireCraft turned the system proxy on, so it gets switched off again on quit.
    owns_system_proxy: AtomicBool,
}

impl Engine {
    /// Blocking: loads the settings and the root certificate (creating it on the first launch).
    pub fn open() -> R<Arc<Self>> {
        let settings = Settings::load();
        let ca_dir = std::env::var("WIRECRAFT_CA_DIR").map(Into::into).unwrap_or_else(|_| wirecraft_core::ca::default_ca_dir());
        let ca = match CertAuthority::load_or_create(&ca_dir) {
            Ok(ca) => ca,
            Err(e) => {
                tracing::error!("CA at {} unusable ({e:#}); generating a new one", ca_dir.display());
                CertAuthority::generate(&ca_dir).map_err(|e| format!("Could not create a root certificate in {}: {e:#}", ca_dir.display()))?
            }
        };
        // a previous run that crashed or was killed may have left the OS proxy on: take responsibility for it again
        let owned = settings.system_proxy_owned;
        if owned {
            tracing::warn!("the previous session left the system proxy switched on; it will be switched off on quit");
        }
        Ok(Arc::new(Self {
            rt: tokio::runtime::Builder::new_multi_thread().enable_all().thread_name("wirecraft-proxy").build().map_err(err)?,
            store: Store::new(MAX_FLOWS),
            breaks: Default::default(),
            rules: Arc::new(RwLock::new(Arc::new(settings.rules.clone()))),
            ca: RwLock::new(Arc::new(ca)),
            proxy: RwLock::new(None),
            proxy_error: RwLock::new(None),
            settings: RwLock::new(settings),
            schemas: Default::default(),
            owns_system_proxy: AtomicBool::new(owned),
        }))
    }

    /// Changes to the store, coalesced into a batch every ~60 ms.
    pub fn feed(&self) -> mpsc::UnboundedReceiver<Feed> {
        let (tx, rx) = mpsc::unbounded();
        let mut events = self.store.subscribe();
        self.rt.spawn(async move {
            let mut buf = Batch::default();
            let mut tick = tokio::time::interval(Duration::from_millis(60));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                let sent = tokio::select! {
                    r = events.recv() => match r {
                        Ok(ev) => { buf.push(ev); Ok(()) }
                        Err(RecvError::Lagged(_)) => { buf = Batch::default(); tx.unbounded_send(Feed::Resync) }
                        Err(RecvError::Closed) => return,
                    },
                    _ = tick.tick() => match buf.take() {
                        Some(b) => tx.unbounded_send(Feed::Events(b)),
                        None => Ok(()),
                    },
                };
                if sent.is_err() {
                    return;
                }
            }
        });
        rx
    }

    /// Resolves on Ctrl+C, `kill` or logout, so that quitting that way also restores the system proxy.
    pub fn quit_signal(&self) -> futures::channel::oneshot::Receiver<()> {
        let (tx, rx) = futures::channel::oneshot::channel();
        self.rt.spawn(async move {
            #[cfg(unix)]
            {
                use tokio::signal::unix::{SignalKind, signal};
                let (Ok(mut term), Ok(mut int), Ok(mut hup)) =
                    (signal(SignalKind::terminate()), signal(SignalKind::interrupt()), signal(SignalKind::hangup()))
                else {
                    return;
                };
                tokio::select! {
                    _ = term.recv() => {}
                    _ = int.recv() => {}
                    _ = hup.recv() => {}
                }
            }
            #[cfg(not(unix))]
            if tokio::signal::ctrl_c().await.is_err() {
                return;
            }
            let _ = tx.send(());
        });
        rx
    }

    // ------------------------------------------------------------ settings

    pub fn settings(&self) -> Settings {
        self.settings.read().clone()
    }

    pub fn edit_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut s = self.settings.write();
        f(&mut s);
        s.save();
    }

    pub fn rules(&self) -> Arc<Rules> {
        self.rules.read().clone()
    }

    pub fn edit_rules(&self, f: impl FnOnce(&mut Rules)) {
        let mut rules = (**self.rules.read()).clone();
        f(&mut rules);
        *self.rules.write() = Arc::new(rules.clone());
        self.edit_settings(|s| s.rules = rules);
    }

    pub fn set_intercept(&self, cfg: InterceptConfig) {
        if let Some(p) = self.proxy.read().as_ref() {
            p.set_intercept(cfg.clone());
        }
        self.edit_settings(|s| s.intercept = cfg);
    }

    // ------------------------------------------------------------ proxy

    pub fn status(&self) -> ProxyStatus {
        let s = self.settings.read();
        ProxyStatus {
            addr: self.proxy.read().as_ref().map(|p| p.local_addr()),
            port: s.port,
            listen_all: s.listen_all,
            error: self.proxy_error.read().clone(),
        }
    }

    fn proxy(&self) -> R<Arc<Proxy>> {
        self.proxy.read().clone().ok_or_else(|| "The proxy is not running".to_string())
    }

    /// Blocking: stop the running proxy (if any) and start one from the current settings and certificate.
    pub fn restart(&self) -> ProxyStatus {
        let old = self.proxy.write().take();
        let had_old = old.is_some();
        drop(old); // dropping the last Arc signals the accept loop to stop
        let (port, listen_all, intercept) = {
            let s = self.settings.read();
            (s.port, s.listen_all, s.intercept.clone())
        };
        let listen = SocketAddr::from((if listen_all { [0, 0, 0, 0] } else { [127, 0, 0, 1] }, port));
        let ca = self.ca.read().clone();
        let error = self.rt.block_on(async {
            let mut last = None;
            // the previous listener closes asynchronously; give it a moment to release the port
            for attempt in 0..if had_old { 10 } else { 1 } {
                if attempt > 0 {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                let opts = ProxyOptions { listen, intercept: intercept.clone(), rules: self.rules.clone(), breaks: self.breaks.clone(), ..Default::default() };
                match Proxy::start(ca.clone(), self.store.clone(), opts).await {
                    Ok(p) => {
                        tracing::info!("proxy on {}", p.local_addr());
                        *self.proxy.write() = Some(Arc::new(p));
                        return None;
                    }
                    Err(e) => last = Some(describe_bind_error(&e, port)),
                }
            }
            last
        });
        if let Some(e) = &error {
            tracing::error!("{e}");
        }
        *self.proxy_error.write() = error;
        self.status()
    }

    /// Blocking: listen somewhere else. A system proxy WireCraft switched on follows the new port.
    pub fn listen_on(&self, port: u16, listen_all: bool) -> ProxyStatus {
        self.edit_settings(|s| {
            s.port = port;
            s.listen_all = listen_all;
        });
        let st = self.restart();
        if self.owns_system_proxy.load(Ordering::Relaxed)
            && let Err(e) = self.set_system_proxy(st.running())
        {
            tracing::warn!("re-pointing the system proxy: {e}");
        }
        st
    }

    pub fn requests_total(&self) -> u64 {
        self.proxy.read().as_ref().map_or(0, |p| p.requests_total())
    }

    pub fn replay(&self, id: u64) -> R<u64> {
        let _rt = self.rt.enter();
        self.proxy()?.replay(id).map_err(err)
    }

    /// Send a new request through the proxy (rules apply).
    pub fn send(&self, method: &str, url: &str, headers: &Headers, body: String) -> R<u64> {
        let _rt = self.rt.enter();
        self.proxy()?.send(method, url, headers, body.into_bytes().into(), "WireCraft · compose").map_err(err)
    }

    // ------------------------------------------------------------ system proxy

    pub fn owns_system_proxy(&self) -> bool {
        self.owns_system_proxy.load(Ordering::Relaxed)
    }

    /// Blocking.
    pub fn set_system_proxy(&self, on: bool) -> R<sysproxy::SystemProxy> {
        let s = self.settings();
        if !on {
            let r = sysproxy::disable(s.port, s.system_proxy_before.as_ref())?;
            self.own_system_proxy(false, None);
            return Ok(r);
        }
        if !self.status().running() {
            return Err("The proxy isn't running, so nothing would reach the internet".into());
        }
        // written down first: after a crash in between, the next launch can still undo it
        if !self.owns_system_proxy() {
            // a system that already points here has nothing worth going back to
            let before = if sysproxy::status(s.port).enabled { None } else { sysproxy::snapshot() };
            self.own_system_proxy(true, before);
        }
        sysproxy::enable(s.port, &s.system_proxy_bypass).inspect_err(|_| self.restore_system_proxy())
    }

    fn own_system_proxy(&self, on: bool, before: Option<serde_json::Value>) {
        self.owns_system_proxy.store(on, Ordering::Relaxed);
        self.edit_settings(|s| {
            s.system_proxy_owned = on;
            s.system_proxy_before = before;
        });
    }

    /// Blocking: switch the OS proxy off if WireCraft turned it on (quit, or a proxy that can't start).
    pub fn restore_system_proxy(&self) {
        if self.owns_system_proxy() {
            match self.set_system_proxy(false) {
                Ok(_) => tracing::info!("system proxy switched off"),
                Err(e) => tracing::warn!("restoring system proxy: {e}"),
            }
        }
    }

    // ------------------------------------------------------------ .proto files

    pub fn schemas(&self) -> Arc<Schemas> {
        self.schemas.read().clone()
    }

    /// Blocking: read the .proto files again.
    pub fn load_schemas(&self) {
        let new = Schemas::load(&self.settings().proto_paths);
        *self.schemas.write() = Arc::new(new);
    }

    // ------------------------------------------------------------ certificate

    pub fn ca_info(&self) -> CaInfo {
        self.ca.read().info().clone()
    }

    /// Blocking.
    pub fn trust_status(&self) -> Vec<system::TrustEntry> {
        let i = self.ca_info();
        system::trust_status(&i.cert_path, &i.common_name)
    }

    /// Blocking: the platform asks for permission.
    pub fn install_ca(&self) -> R<String> {
        system::install_system(&self.ca_info().dir)
    }

    /// Blocking: Firefox keeps a list of its own, and on Linux Chrome does too.
    pub fn install_nss(&self, firefox: bool) -> R<String> {
        system::install_nss(&self.ca_info().dir, firefox)
    }

    /// Blocking: DER for `.der`/`.cer` names, PEM otherwise.
    pub fn export_ca(&self, path: &Path) -> R<()> {
        let ca = self.ca.read().clone();
        let der = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("der") || e.eq_ignore_ascii_case("cer"));
        if der { std::fs::write(path, ca.der()) } else { std::fs::write(path, ca.pem()) }.map_err(err)
    }

    /// Blocking: replace the root certificate. Devices that trusted the old one must trust the new one.
    pub fn regenerate_ca(&self) -> R<ProxyStatus> {
        let ca = CertAuthority::generate(Path::new(&self.ca_info().dir)).map_err(err)?;
        *self.ca.write() = Arc::new(ca);
        Ok(self.restart())
    }

    /// Blocking: fetch https://wirecraft.check through the proxy with curl, which uses the system trust store.
    pub fn verify_interception(&self) -> R<String> {
        let proxy = format!("http://127.0.0.1:{}", self.proxy()?.local_addr().port());
        let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let mut cmd = std::process::Command::new("curl");
        cmd.args(["-sS", "--max-time", "8", "-o", null, "-w", "%{http_code}", "-x", &proxy, "https://wirecraft.check"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // a local certificate authority publishes no revocation list, and no console window should flash up
            cmd.arg("--ssl-no-revoke").creation_flags(0x0800_0000);
        }
        let out = cmd.output().map_err(|e| format!("curl is not available: {e}"))?;
        let code = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if out.status.success() && code == "200" {
            return Ok("https://wirecraft.check answered through the proxy with a trusted certificate".into());
        }
        let e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if e.is_empty() { format!("wirecraft.check returned {code}") } else { e })
    }

    // ------------------------------------------------------------ flows on disk

    /// Blocking: ids of flows whose decoded request or response body contains `needle`, ignoring ASCII case.
    pub fn search_bodies(&self, needle: &str) -> Vec<u64> {
        let Ok(re) = regex::bytes::RegexBuilder::new(&regex::escape(needle)).case_insensitive(true).build() else { return vec![] };
        let decoded = |b: &[u8], h: &Headers| wirecraft_core::proxy::decoded_body(b, h).0;
        let hit = |f: &wirecraft_core::Flow| re.is_match(&decoded(&f.req_body, &f.req_headers)) || re.is_match(&decoded(&f.resp_body, &f.resp_headers));
        self.store.ids().into_iter().filter(|id| self.store.get(*id).is_some_and(|f| hit(&f))).collect()
    }

    /// Blocking: a HAR file, or a session exported from Charles as JSON.
    pub fn import(&self, path: &Path) -> R<usize> {
        let name = path.display().to_string();
        let text = std::fs::read_to_string(path).map_err(err)?;
        let doc: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| {
            if name.to_ascii_lowercase().ends_with(".chls") {
                "Binary .chls sessions can't be read; in Charles use File → Export Session… and pick JSON or HAR".to_string()
            } else {
                format!("Not a HAR or Charles JSON file: {e}")
            }
        })?;
        if charles::looks_like(&doc) { charles::import(&self.store, &doc, &name) } else { har::import(&self.store, &text, &name) }
    }

    /// Blocking: write `ids` (or everything) as HAR; returns how many requests were written.
    pub fn export_har(&self, ids: Option<Vec<u64>>, path: &Path) -> R<usize> {
        let flows: Vec<_> = ids.unwrap_or_else(|| self.store.ids()).into_iter().filter_map(|id| self.store.get(id)).collect();
        let text = serde_json::to_string_pretty(&har::build(&flows, VERSION)).map_err(err)?;
        std::fs::write(path, text).map_err(err)?;
        Ok(flows.len())
    }

    /// Blocking: save the capture as a named session.
    pub fn save_session(&self, name: &str) -> R<()> {
        let clean: String = name.trim().chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '-' }).collect();
        if clean.is_empty() {
            return Err("Give the session a name".into());
        }
        std::fs::create_dir_all(sessions_dir()).map_err(err)?;
        self.export_har(None, &sessions_dir().join(format!("{clean}.har"))).map(|_| ())
    }
}

fn sessions_dir() -> PathBuf {
    wirecraft_core::paths::data_dir().join("sessions")
}

pub fn logs_dir() -> PathBuf {
    wirecraft_core::paths::data_dir().join("logs")
}

/// Blocking: saved sessions, newest first.
pub fn sessions() -> Vec<Session> {
    let mut out: Vec<Session> = std::fs::read_dir(sessions_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "har"))
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            let modified = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64() * 1000.0;
            Some(Session { name: e.path().file_stem()?.to_string_lossy().into_owned(), path: e.path(), size: md.len(), modified })
        })
        .collect();
    out.sort_by(|a, b| b.modified.total_cmp(&a.modified));
    out
}

pub fn delete_session(path: &Path) -> R<()> {
    // only ever delete inside the sessions folder
    if path.parent() != Some(sessions_dir().as_path()) {
        return Err("Not a saved session".into());
    }
    std::fs::remove_file(path).map_err(err)
}

fn describe_bind_error(e: &anyhow::Error, port: u16) -> String {
    match e.downcast_ref::<std::io::Error>().map(|e| e.kind()) {
        Some(std::io::ErrorKind::AddrInUse) => match system::check_port(port, None).owner {
            Some(o) => format!("Port {port} is already in use by {o}"),
            None => format!("Port {port} is already in use"),
        },
        Some(std::io::ErrorKind::PermissionDenied) => format!("Not permitted to listen on port {port}"),
        _ => format!("Could not start the proxy on port {port}: {e}"),
    }
}

/// Store events since the last tick, keeping only the latest upsert of each flow.
#[derive(Default)]
struct Batch {
    events: Vec<StoreEvent>,
    /// flow id → position in `events` since the last removal
    latest: std::collections::HashMap<u64, usize>,
}

impl Batch {
    fn push(&mut self, ev: StoreEvent) {
        match &ev {
            StoreEvent::Upsert { flow } => {
                if let Some(&i) = self.latest.get(&flow.id) {
                    self.events[i] = ev;
                    return;
                }
                self.latest.insert(flow.id, self.events.len());
            }
            StoreEvent::Cleared => *self = Self::default(),
            StoreEvent::Removed { .. } => self.latest.clear(),
        }
        self.events.push(ev);
    }

    fn take(&mut self) -> Option<Vec<StoreEvent>> {
        self.latest.clear();
        (!self.events.is_empty()).then(|| std::mem::take(&mut self.events))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::flow;

    fn upsert(id: u64, status: Option<u16>) -> StoreEvent {
        let mut f = flow("GET", "a", "/", status);
        f.id = id;
        StoreEvent::Upsert { flow: Box::new(f) }
    }

    #[test]
    fn batches_keep_the_latest_state_in_order() {
        let mut b = Batch::default();
        b.push(upsert(1, None));
        b.push(upsert(2, None));
        b.push(upsert(1, Some(200)));
        b.push(StoreEvent::Removed { ids: vec![1] });
        b.push(upsert(1, Some(201)));
        let ev = b.take().unwrap();
        assert_eq!(ev.len(), 4);
        assert!(matches!(&ev[0], StoreEvent::Upsert { flow } if flow.status == Some(200)));
        assert!(matches!(&ev[3], StoreEvent::Upsert { flow } if flow.status == Some(201)));
        b.push(upsert(3, None));
        b.push(StoreEvent::Cleared);
        assert!(matches!(b.take().unwrap()[..], [StoreEvent::Cleared]));
        assert!(b.take().is_none());
    }
}
