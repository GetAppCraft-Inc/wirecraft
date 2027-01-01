//! The first-run guide and the settings.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wirecraft_backend::sysproxy::{self, SystemProxy};
use wirecraft_backend::system::{self, TrustEntry};
use wirecraft_core::InterceptMode;

use super::widgets::{bad, chip, dot, glyph, icon_button, info, job, label, mono, notify, ok, sheet};
use super::{Workspace, engine, format, pal, updater};
use crate::assets::icon;
use crate::engine::{Engine, R, VERSION};
use crate::theme::{MONO_FONT, Pal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Welcome,
    General,
    Certificate,
    Decryption,
    Devices,
    Protobuf,
    Updates,
    About,
}

const PAGES: [(Page, &str, &str); 8] = [
    (Page::Welcome, "circle-check", "Get started"),
    (Page::General, "settings", "Proxy"),
    (Page::Certificate, "shield-check", "Certificate"),
    (Page::Decryption, "lock-open", "Decryption"),
    (Page::Devices, "smartphone", "Phones & devices"),
    (Page::Protobuf, "braces", "Protobuf"),
    (Page::Updates, "download", "Updates"),
    (Page::About, "info", "About"),
];

pub struct Setup {
    ws: Entity<Workspace>,
    engine: Arc<Engine>,
    page: Page,
    port: Entity<InputState>,
    bypass: Entity<InputState>,
    listed: Entity<TextareaState>,
    never: Entity<TextareaState>,
    trust: Option<Vec<TrustEntry>>,
    system: Option<SystemProxy>,
    /// What is running in the background, by the name of its button.
    busy: Option<&'static str>,
    verified: Option<R<String>>,
    android: bool,
    /// The address in the QR code and its picture.
    qr: Option<(String, Arc<Image>)>,
}

/// Hosts from a text box: one per line or separated by commas.
fn hosts(text: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for h in text.split(['\n', ',']).map(str::trim).filter(|h| !h.is_empty()) {
        if !v.iter().any(|x| x == h) {
            v.push(h.to_string());
        }
    }
    v
}

fn qr_image(text: &str) -> Option<Arc<Image>> {
    let svg = qrcode::QrCode::new(text).ok()?.render::<qrcode::render::svg::Color>().min_dimensions(360, 360).quiet_zone(true).build();
    Some(Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes())))
}

impl Setup {
    pub fn new(ws: Entity<Workspace>, engine: Arc<Engine>, page: Page, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let s = engine.settings();
        let port = cx.new(|cx| InputState::new(window, cx).default_value(s.port.to_string()));
        let bypass = cx.new(|cx| InputState::new(window, cx).default_value(s.system_proxy_bypass.clone()));
        let listed = cx.new(|cx| TextareaState::new(window, cx).placeholder("api.example.com\n*.example.com").default_value(s.intercept.listed.join("\n")));
        let never = cx.new(|cx| TextareaState::new(window, cx).placeholder("*.bank.example").default_value(s.intercept.never.join("\n")));
        cx.subscribe_in(&port, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.apply_port(window, cx);
            }
        })
        .detach();
        cx.subscribe_in(&bypass, window, |this, i, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                let v = i.read(cx).value().to_string();
                this.engine.edit_settings(|s| s.system_proxy_bypass = v);
            }
            // the system has its own copy of the list
            InputEvent::Blur | InputEvent::PressEnter { .. } if this.engine.owns_system_proxy() => this.system_proxy(true, window, cx),
            _ => {}
        })
        .detach();
        for list in [&listed, &never] {
            cx.subscribe(list, |this, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Blur) {
                    this.save_hosts(cx);
                }
            })
            .detach();
        }
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();
        // closing the window of settings without leaving a list first
        cx.on_release(|this, cx| this.save_hosts(cx)).detach();
        engine.edit_settings(|s| s.onboarded = true);
        let mut this = Self { ws, engine, page, port, bypass, listed, never, trust: None, system: None, busy: None, verified: None, android: false, qr: None };
        this.refresh(window, cx);
        this
    }

    fn save_hosts(&mut self, cx: &mut App) {
        let mut cfg = self.engine.settings().intercept;
        let (listed, never) = (hosts(&self.listed.read(cx).value()), hosts(&self.never.read(cx).value()));
        if cfg.listed != listed || cfg.never != never {
            (cfg.listed, cfg.never) = (listed, never);
            self.engine.set_intercept(cfg);
        }
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        job(&self.engine.clone(), window, cx, |e| (e.trust_status(), sysproxy::status(e.settings().port)), |this, (trust, system), _, cx| {
            let trusted = trust.iter().find(|t| t.id == "system").map(|t| t.state == "trusted");
            this.trust = Some(trust);
            this.system = Some(system);
            this.ws.update(cx, |ws, cx| {
                ws.trusted = trusted;
                cx.notify();
            });
            cx.notify();
        });
    }

    /// Run `work` in the background while the button `name` shows that it is busy.
    fn run<T: Send + 'static>(
        &mut self,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Engine) -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(name);
        cx.notify();
        job(&self.engine.clone(), window, cx, work, move |this, r, window, cx| {
            this.busy = None;
            done(this, r, window, cx);
            this.refresh(window, cx);
            cx.notify();
        });
    }

    fn apply_port(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.port.read(cx).value().trim().parse::<u16>() {
            Ok(p) if p > 0 => self.listen(p, self.engine.settings().listen_all, window, cx),
            _ => notify(bad, "Not a port", "Enter a number from 1 to 65535.", window, cx),
        }
    }

    fn listen(&mut self, port: u16, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.run("listen", window, cx, move |e| e.listen_on(port, all), |this, st, window, cx| {
            match &st.error {
                Some(e) => notify(bad, "The proxy didn't start", e.clone(), window, cx),
                None => notify(ok, format!("Listening on port {}", st.port), if st.listen_all { "Open to devices on your network" } else { "This computer only" }, window, cx),
            }
            this.qr = None;
            this.ws.update(cx, |ws, cx| {
                ws.status = st;
                cx.notify();
            });
        });
    }

    fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run("install", window, cx, |e| e.install_ca(), |_, r, window, cx| match r {
            Ok(m) => notify(ok, "Certificate installed", m, window, cx),
            Err(e) => notify(bad, "The certificate wasn't installed", e, window, cx),
        });
    }

    fn install_nss(&mut self, name: &'static str, firefox: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.run(name, window, cx, move |e| e.install_nss(firefox), move |_, r, window, cx| match r {
            Ok(m) => notify(ok, if firefox { "Firefox is set up" } else { "Chrome is set up" }, m, window, cx),
            Err(e) => notify(bad, "That didn't work", e, window, cx),
        });
    }

    fn export(&mut self, name: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.ws.clone().update(cx, |ws, cx| ws.save_as(name, window, cx, |e, path| e.export_ca(&path).map(|_| "Certificate saved".into())));
    }

    fn regenerate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            "Create a new root certificate?",
            Some("Every computer, browser and phone that trusts the current one has to trust the new one before WireCraft can decrypt its traffic again."),
            &["Create a new one", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.verified = None;
                this.run("regenerate", window, cx, |e| e.regenerate_ca(), |this, r, window, cx| match r {
                    Ok(st) => {
                        notify(ok, "New root certificate created", "Install it again where you need it.", window, cx);
                        this.ws.update(cx, |ws, _| ws.status = st);
                    }
                    Err(e) => notify(bad, "Couldn't create a certificate", e, window, cx),
                });
            });
        })
        .detach();
    }

    fn system_proxy(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.run("system", window, cx, move |e| e.set_system_proxy(on), |_, r, window, cx| {
            if let Err(e) = r {
                notify(bad, "Couldn't change the system proxy", e, window, cx);
            }
        });
    }

    fn set_mode(&mut self, mode: InterceptMode, cx: &mut Context<Self>) {
        let mut cfg = self.engine.settings().intercept;
        cfg.mode = mode;
        self.engine.set_intercept(cfg);
        cx.notify();
    }

    // ------------------------------------------------------------ pages

    fn button(&self, name: &'static str, text: impl Into<SharedString>) -> Button {
        Button::new(name).label(text).loading(self.busy == Some(name)).disabled(self.busy.is_some())
    }

    fn trusted(&self) -> Option<bool> {
        self.trust.as_ref()?.iter().find(|t| t.id == "system").map(|t| t.state == "trusted")
    }

    fn proxy_line(&self, cx: &App) -> (bool, String) {
        let st = &self.ws.read(cx).status;
        match (&st.addr, &st.error) {
            (Some(a), _) => (true, format!("Listening on {}, port {}", if st.listen_all { "every address".to_string() } else { a.ip().to_string() }, a.port())),
            (None, Some(e)) => (false, e.clone()),
            (None, None) => (false, "Not running".into()),
        }
    }

    fn step(&self, n: usize, done: Option<bool>, title: &str, text: String, action: Option<AnyElement>, p: &Pal) -> Div {
        let mark = match done {
            Some(true) => div().child(glyph("check", 14., p.ok)).bg(p.ok_soft),
            _ => div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent_text).bg(p.accent_soft).child(n.to_string()),
        };
        h_flex()
            .p_4()
            .gap_4()
            .rounded(px(10.))
            .border_1()
            .border_color(p.border)
            .bg(p.raised)
            .child(mark.size(px(28.)).flex_none().flex().items_center().justify_center().rounded_full())
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                    .child(div().text_size(px(12.)).text_color(p.text2).child(text)),
            )
            .children(action)
    }

    fn welcome(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let (running, line) = self.proxy_line(cx);
        let port = self.engine.settings().port;
        let trusted = self.trusted();
        let go = |id: &'static str, text: &'static str, to: Page| Button::new(id).outline().label(text).on_click(cx.listener(move |this, _, _, cx| this.go(to, cx))).into_any_element();
        let address = format!("127.0.0.1:{port}");
        let copied = address.clone();
        let auto = self.system.as_ref().is_some_and(|s| s.supported);
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_4()
                    .pb_2()
                    .child(img("logo.png").size(px(72.)).flex_none())
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("Welcome to WireCraft"))
                            .child(div().text_color(p.text2).child("Three steps, and every request your programs make shows up here, readable.")),
                    ),
            )
            .child(self.step(1, Some(running), "The proxy is running", line, (!running).then(|| go("fix-port", "Change port", Page::General)), p))
            .child(self.step(
                2,
                trusted,
                "Trust the certificate",
                match trusted {
                    None => "Checking…".into(),
                    Some(true) => "This computer trusts WireCraft, so HTTPS can be decrypted.".into(),
                    Some(false) => "WireCraft made a root certificate that exists only on this computer. Trusting it lets WireCraft decrypt HTTPS.".into(),
                },
                (trusted == Some(false)).then(|| self.button("install", "Install certificate").primary().on_click(cx.listener(|this, _, window, cx| this.install(window, cx))).into_any_element()),
                p,
            ))
            .child(self.step(
                3,
                None,
                "Point your programs at it",
                if auto { format!("Use the system proxy for everything, or set {address} as the HTTP proxy of a single program.") } else { format!("Set {address} as the HTTP and HTTPS proxy in your system or browser settings, or for a single program.") },
                Some(if auto {
                    self.button("system", if self.engine.owns_system_proxy() { "Turn off system proxy" } else { "Use as system proxy" })
                        .outline()
                        .on_click(cx.listener(|this, _, window, cx| this.system_proxy(!this.engine.owns_system_proxy(), window, cx)))
                        .into_any_element()
                } else {
                    Button::new("copy-address").outline().icon(icon("copy")).label("Copy address").on_click(cx.listener(move |this, _, window, cx| this.copy(copied.clone(), "Copied address", window, cx))).into_any_element()
                }),
                p,
            ))
            .child(
                h_flex()
                    .pt_2()
                    .gap_2()
                    .child(go("phone", "Connect a phone…", Page::Devices))
                    .child(div().flex_1())
                    .child(Button::new("done").primary().label("Start capturing").on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))),
            )
    }

    fn general(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let s = self.engine.settings();
        let (running, line) = self.proxy_line(cx);
        let color = if running { p.ok } else { p.bad };
        let theme = s.theme.clone();
        v_flex()
            .gap_5()
            .child(h_flex().gap_2().p_3().rounded(px(8.)).bg(if running { p.ok_soft } else { p.bad_soft }).text_color(color).child(dot(7., color)).child(div().flex_1().min_w_0().child(line)))
            .child(setting(
                "Port",
                "Programs connect to this port on this computer.",
                h_flex()
                    .gap_2()
                    .child(div().w(px(90.)).child(Input::new(&self.port).font_family(MONO_FONT)))
                    .child(self.button("listen", if running { "Apply" } else { "Try again" }).outline().on_click(cx.listener(|this, _, window, cx| this.apply_port(window, cx)))),
                p,
            ))
            .child(setting(
                "Allow other devices",
                "Listen on your network as well, for phones and other computers. Anyone on the network can then use this proxy.",
                Switch::new("listen-all").small().checked(s.listen_all).on_click(cx.listener(move |this, on: &bool, window, cx| this.listen(this.engine.settings().port, *on, window, cx))),
                p,
            ))
            .child(match &self.system {
                Some(sys) if sys.supported => setting(
                    "System proxy",
                    format!("Send the traffic of this computer through WireCraft ({}). The earlier settings come back when you quit.", sys.backend),
                    Switch::new("system-proxy").small().checked(self.engine.owns_system_proxy()).on_click(cx.listener(|this, on: &bool, window, cx| this.system_proxy(*on, window, cx))),
                    p,
                ),
                Some(_) => setting("System proxy", format!("WireCraft can't switch this on here yet. In your system's network settings, set the HTTP and HTTPS proxy to 127.0.0.1, port {}.", s.port), div(), p),
                None => div(),
            })
            .when(self.system.as_ref().is_some_and(|s| s.supported), |el| {
                el.child(v_flex().gap_1().child(label("Hosts that bypass the system proxy", p)).child(Input::new(&self.bypass).font_family(MONO_FONT)))
            })
            .child(setting(
                "Appearance",
                "Follow the system, or always dark or light.",
                h_flex().gap_1().children([("system", "System"), ("dark", "Dark"), ("light", "Light")].map(|(k, name)| {
                    chip(k, name, theme == k, p).on_click(cx.listener(move |this, _, _, cx| this.ws.update(cx, |ws, cx| ws.set_theme(k, cx))))
                })),
                p,
            ))
    }

    fn certificate(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let ca = self.engine.ca_info();
        let day = |t: i64| format::date(t);
        let trust = self.trust.iter().flatten().map(|t| {
            let (name, color) = match t.state {
                "trusted" => ("circle-check", p.ok),
                "untrusted" => ("circle-alert", p.warn),
                _ => ("minus", p.text3),
            };
            h_flex().h(px(34.)).px_3().gap_3().border_b_1().border_color(p.line).child(glyph(name, 14., color)).child(div().flex_1().child(t.name.clone())).child(div().text_size(px(12.)).text_color(color).child(t.detail.clone()))
        });
        let manual = system::manual_commands(&ca.dir);
        let family = system::os_info().family;
        let platform = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { family.as_str() };
        let commands = [(platform, "By hand, in a terminal"), ("node", "Node.js")].into_iter().filter_map(|(k, name)| {
            let text = manual[k][0].as_str()?.to_string();
            let copy = text.clone();
            Some(
                v_flex().gap_1().child(label(name, p)).child(
                    h_flex().px_3().py_2().gap_2().rounded(px(6.)).bg(p.sunken).child(mono().flex_1().min_w_0().text_size(px(11.)).child(text)).child(
                        icon_button(SharedString::from(format!("copy-{k}")), "copy", "Copy command").xsmall().on_click(cx.listener(move |this, _, window, cx| this.copy(copy.clone(), "Copied command", window, cx))),
                    ),
                ),
            )
        });
        let trusted = self.trusted() == Some(true);
        v_flex()
            .gap_4()
            .child(div().text_color(p.text2).child("WireCraft decrypts HTTPS with certificates signed by its own root certificate. It was made on this computer and its private key never leaves it."))
            .child(
                h_flex()
                    .gap_2()
                    .child(self.button("install", if trusted { "Install again" } else { "Install certificate" }).when(!trusted, |b| b.primary()).when(trusted, |b| b.outline()).on_click(cx.listener(|this, _, window, cx| this.install(window, cx))))
                    .child(self.button("verify", "Test decryption").outline().on_click(cx.listener(|this, _, window, cx| {
                        this.verified = None;
                        this.run("verify", window, cx, |e| e.verify_interception(), |this, r, _, _| this.verified = Some(r));
                    })))
                    .child(Button::new("pem").ghost().label("Save as .pem").on_click(cx.listener(|this, _, window, cx| this.export("wirecraft-root.pem", window, cx))))
                    .child(Button::new("der").ghost().label("Save as .cer").on_click(cx.listener(|this, _, window, cx| this.export("wirecraft-root.cer", window, cx)))),
            )
            .child(
                h_flex()
                    .gap_2()
                    // elsewhere Chrome asks the system
                    .when(cfg!(target_os = "linux"), |el| {
                        el.child(self.button("nss", "Also trust in Chrome").outline().on_click(cx.listener(|this, _, window, cx| this.install_nss("nss", false, window, cx))))
                    })
                    .child(self.button("firefox", "Also trust in Firefox").outline().on_click(cx.listener(|this, _, window, cx| this.install_nss("firefox", true, window, cx)))),
            )
            .when_some(self.verified.clone(), |el, r| {
                let (name, color, soft, text) = match r {
                    Ok(t) => ("circle-check", p.ok, p.ok_soft, t),
                    Err(t) => ("circle-alert", p.bad, p.bad_soft, t),
                };
                el.child(h_flex().items_start().gap_2().p_3().rounded(px(6.)).bg(soft).text_color(color).text_size(px(12.)).child(glyph(name, 14., color)).child(div().flex_1().min_w_0().child(text)))
            })
            .child(v_flex().rounded(px(8.)).border_1().border_color(p.border).overflow_hidden().children(trust))
            .children(commands)
            .child(
                v_flex()
                    .gap_1()
                    .text_size(px(11.5))
                    .text_color(p.text3)
                    .child(format!("{} · {} · valid from {} to {}", ca.common_name, ca.key_algorithm, day(ca.not_before), day(ca.not_after)))
                    .child(mono().text_size(px(10.5)).child(format!("SHA-256 {}", ca.sha256))),
            )
            .child(h_flex().child(self.button("regenerate", "Create a new root certificate…").danger().outline().on_click(cx.listener(|this, _, window, cx| this.regenerate(window, cx)))))
    }

    fn decryption(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let mode = self.engine.settings().intercept.mode;
        let option = |id: &'static str, m: InterceptMode, title: &'static str, text: &'static str| {
            let on = m == mode;
            h_flex()
                .id(id)
                .role(Role::RadioButton)
                .aria_label(title)
                .aria_selected(on)
                .p_3()
                .gap_3()
                .rounded(px(8.))
                .border_1()
                .border_color(if on { p.accent } else { p.border })
                .when(on, |el| el.bg(p.accent_soft))
                .cursor_pointer()
                .hover(|s| s.border_color(p.accent))
                .child(div().size(px(14.)).flex_none().rounded_full().border_1().border_color(if on { p.accent } else { p.text3 }).flex().items_center().justify_center().when(on, |el| el.child(dot(6., p.accent))))
                .child(v_flex().flex_1().min_w_0().child(div().font_weight(FontWeight::MEDIUM).child(title)).child(div().text_size(px(12.)).text_color(p.text2).child(text)))
                .on_click(cx.listener(move |this, _, _, cx| this.set_mode(m, cx)))
        };
        let area = |title: &'static str, state: &Entity<TextareaState>| {
            v_flex().gap_1().child(label(title, p)).child(div().h(px(110.)).rounded(px(6.)).border_1().border_color(p.border).bg(p.sunken).overflow_hidden().child(Textarea::new(state).appearance(false).bordered(false).h(relative(1.)).font_family(MONO_FONT).text_size(px(12.))))
        };
        v_flex()
            .gap_3()
            .child(option("mode-all", InterceptMode::All, "Decrypt everything", "Every HTTPS host except those listed below."))
            .child(option("mode-listed", InterceptMode::Listed, "Only the hosts I list", "All other HTTPS connections pass through untouched."))
            .child(option("mode-off", InterceptMode::Off, "Decrypt nothing", "You see which hosts are contacted, but not what is sent."))
            .when(mode == InterceptMode::Listed, |el| el.child(area("Decrypt these hosts, one per line", &self.listed)))
            .when(mode != InterceptMode::Off, |el| el.child(area("Never decrypt these hosts, one per line", &self.never)))
            .child(div().text_size(px(11.5)).text_color(p.text3).child("*.example.com covers every subdomain. Programs that only accept their own certificate, such as many banking apps, work only when their host is never decrypted."))
    }

    fn devices(&mut self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let s = self.engine.settings();
        if !s.listen_all {
            return v_flex()
                .gap_4()
                .child(div().text_color(p.text2).child("To capture a phone or another computer, WireCraft has to listen on your network, not only on this computer. Anyone on the network can then use this proxy, so do this on a network you trust."))
                .child(h_flex().child(self.button("listen", "Allow other devices").primary().on_click(cx.listener(|this, _, window, cx| this.listen(this.engine.settings().port, true, window, cx)))));
        }
        let Some(ip) = system::lan_ip() else {
            return v_flex().child(div().text_color(p.text2).child("This computer doesn't seem to be connected to a network."));
        };
        let url = format!("http://{ip}:{}/cert.{}", s.port, if self.android { "der" } else { "pem" });
        if self.qr.as_ref().is_none_or(|q| q.0 != url) {
            self.qr = qr_image(&url).map(|i| (url.clone(), i));
        }
        let last = if self.android {
            "Open the downloaded file under Settings ▸ Security ▸ Install a certificate ▸ CA certificate. Apps use it only if their developer allows that; browsers do."
        } else {
            "Install the profile in Settings, then switch it on under General ▸ About ▸ Certificate Trust Settings."
        };
        let steps = [
            "Connect the device to the same Wi-Fi network as this computer.".to_string(),
            format!("In its Wi-Fi settings, set the HTTP proxy to manual: server {ip}, port {}.", s.port),
            "Scan the code, or open the address below it, to download the certificate.".into(),
            last.into(),
        ];
        let copy = url.clone();
        v_flex()
            .gap_4()
            .child(h_flex().gap_1().children([(false, "iPhone & iPad"), (true, "Android")].map(|(a, name)| {
                chip(name, name, self.android == a, p).on_click(cx.listener(move |this, _, _, cx| {
                    this.android = a;
                    cx.notify();
                }))
            })))
            .child(
                h_flex()
                    .items_start()
                    .gap_6()
                    .child(v_flex().flex_1().min_w_0().gap_3().children(steps.into_iter().enumerate().map(|(i, t)| {
                        h_flex()
                            .items_start()
                            .gap_3()
                            .child(div().size(px(22.)).flex_none().flex().items_center().justify_center().rounded_full().bg(p.accent_soft).text_color(p.accent_text).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).child((i + 1).to_string()))
                            .child(div().flex_1().min_w_0().child(t))
                    })))
                    .child(
                        v_flex()
                            .flex_none()
                            .items_center()
                            .gap_2()
                            .when_some(self.qr.clone(), |el, (_, image)| el.child(div().p_2().rounded(px(10.)).bg(white()).child(img(image).size(px(180.)))))
                            .child(h_flex().gap_1().child(mono().text_size(px(11.)).child(url)).child(icon_button("copy-url", "copy", "Copy address").xsmall().on_click(cx.listener(move |this, _, window, cx| this.copy(copy.clone(), "Copied address", window, cx))))),
                    ),
            )
            .child(div().text_size(px(11.5)).text_color(p.text3).child("When you are done, set the device's proxy back to off: without WireCraft running it can't reach the internet."))
    }

    fn add_protos(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions { files: !folder, directories: folder, multiple: true, prompt: Some("Add".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                this.edit_protos(window, cx, |v| {
                    for p in paths {
                        if !v.contains(&p) {
                            v.push(p);
                        }
                    }
                });
            });
        })
        .detach();
    }

    fn edit_protos(&mut self, window: &mut Window, cx: &mut Context<Self>, f: impl FnOnce(&mut Vec<std::path::PathBuf>)) {
        self.engine.edit_settings(|s| f(&mut s.proto_paths));
        self.run("protos", window, cx, |e| e.load_schemas(), |this, _, window, cx| {
            this.ws.update(cx, |ws, cx| ws.load_detail(window, cx));
        });
    }

    fn protobuf(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let schemas = self.engine.schemas();
        let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let rows = schemas.sources.iter().enumerate().map(|(i, s)| {
            let path = s.path.clone();
            let more = s.errors.len().saturating_sub(3);
            v_flex()
                .px_3()
                .py_2()
                .gap_1()
                .border_b_1()
                .border_color(p.line)
                .child(
                    h_flex()
                        .gap_3()
                        .child(glyph(if s.errors.is_empty() { "circle-check" } else { "circle-alert" }, 14., if s.errors.is_empty() { p.ok } else { p.warn }))
                        .child(mono().flex_1().min_w_0().truncate().text_size(px(11.5)).child(s.path.display().to_string()))
                        .child(div().flex_none().text_size(px(11.5)).text_color(p.text2).child(format!("{}, {}", count(s.services, "service"), count(s.messages, "message"))))
                        .child(icon_button(("remove-proto", i), "trash", "Remove from this list").xsmall().on_click(cx.listener(move |this, _, window, cx| this.edit_protos(window, cx, |v| v.retain(|x| *x != path))))),
                )
                .children(s.errors.iter().take(3).map(|e| div().pl(px(26.)).text_size(px(11.5)).text_color(p.warn).child(e.clone())))
                .when(more > 0, |el| el.child(div().pl(px(26.)).text_size(px(11.5)).text_color(p.text3).child(format!("and {} more", count(more, "problem")))))
        });
        let some = !schemas.sources.is_empty();
        v_flex()
            .gap_4()
            .child(div().text_color(p.text2).child("Protobuf messages carry numbers instead of names. With the .proto files of a service, WireCraft shows its gRPC messages as JSON with the real field names."))
            .child(
                h_flex()
                    .gap_2()
                    .child(self.button("add-folder", "Add folder…").primary().on_click(cx.listener(|this, _, window, cx| this.add_protos(true, window, cx))))
                    .child(self.button("add-file", "Add file…").outline().on_click(cx.listener(|this, _, window, cx| this.add_protos(false, window, cx))))
                    .when(some, |el| el.child(self.button("protos", "Read again").ghost().on_click(cx.listener(|this, _, window, cx| this.edit_protos(window, cx, |_| {}))))),
            )
            .when(some, |el| el.child(v_flex().rounded(px(8.)).border_1().border_color(p.border).overflow_hidden().children(rows)))
            .child(div().text_size(px(11.5)).text_color(p.text3).child("Add the folder that imports start from, so that files find each other. The files are only read, and read again at each launch."))
    }

    fn updates(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        use updater::State;
        let state = self.ws.read(cx).update.clone();
        let busy = matches!(state, State::Checking | State::Downloading(..));
        let (name, color, text) = match &state {
            State::Idle => ("info", p.text2, "Not checked yet".to_string()),
            State::Checking => ("info", p.text2, "Checking…".into()),
            State::UpToDate => ("circle-check", p.ok, "You have the newest version".into()),
            State::Available(r) => ("download", p.accent_text, format!("Version {} is available. This copy can't replace itself; get it from the release page.", r.version)),
            State::Downloading(r, at) => ("download", p.accent_text, format!("Downloading {} ({:.0} %)", r.version, at * 100.)),
            State::Ready(r, _) => ("circle-check", p.ok, format!("Version {} is ready to install", r.version)),
            State::Failed(e) => ("circle-alert", p.bad, e.clone()),
        };
        let action = match state {
            State::Ready(..) => Button::new("restart").primary().label("Restart to update").on_click(cx.listener(|this, _, window, cx| this.ws.update(cx, |ws, cx| ws.install_update(window, cx)))),
            State::Available(r) => Button::new("page").primary().label("Open release page").on_click(move |_, _, cx| cx.open_url(&r.page())),
            _ => Button::new("check").outline().label("Check now").loading(busy).disabled(busy).on_click(cx.listener(|this, _, window, cx| this.ws.update(cx, |ws, cx| ws.check_update(true, window, cx)))),
        };
        v_flex()
            .gap_5()
            .child(
                h_flex()
                    .p_4()
                    .gap_3()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.raised)
                    .child(glyph(name, 18., color))
                    .child(v_flex().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).child(format!("WireCraft {VERSION}"))).child(div().text_size(px(12.)).text_color(p.text2).child(text)))
                    .child(action),
            )
            .child(setting(
                "Update automatically",
                "Look for a new version every six hours and download it. It is installed when you choose to restart.",
                Switch::new("auto-update").small().checked(self.engine.settings().auto_update).on_click(cx.listener(|this, on: &bool, _, cx| {
                    let on = *on;
                    this.engine.edit_settings(|s| s.auto_update = on);
                    cx.notify();
                })),
                p,
            ))
            .child(div().text_size(px(11.5)).text_color(p.text3).child("The check asks GitHub for the list of the latest release and sends nothing about you or your traffic. Updates are installed only if they carry WireCraft's signature."))
    }

    fn about(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let os = system::os_info();
        let link = |id: &'static str, name: &'static str, text: &'static str, url: &'static str| Button::new(id).outline().icon(icon(name)).label(text).on_click(move |_, _, cx| cx.open_url(url));
        v_flex()
            .items_center()
            .gap_3()
            .pt_6()
            .child(img("logo.png").size(px(120.)))
            .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child("WireCraft"))
            .child(div().text_color(p.text2).child(if os.pretty_name.is_empty() { format!("Version {VERSION}") } else { format!("Version {VERSION} · {}", os.pretty_name) }))
            .child(div().max_w(px(420.)).text_center().text_color(p.text2).child("See, understand and change what your programs send and receive. Everything stays on this computer."))
            .child(
                h_flex()
                    .pt_3()
                    .gap_2()
                    .child(link("guide", "book-open", "Guide", "https://getappcraft-inc.github.io/wirecraft/docs"))
                    .child(link("source", "code-xml", "Source code", "https://github.com/GetAppCraft-Inc/wirecraft"))
                    .child(Button::new("logs").outline().icon(icon("folder-open")).label("Logs").on_click(cx.listener(|_, _, _, cx| cx.open_with_system(&engine::logs_dir())))),
            )
    }

    fn go(&mut self, to: Page, cx: &mut Context<Self>) {
        self.page = to;
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ws = self.ws.clone();
        window.defer(cx, move |window, cx| ws.update(cx, |ws, cx| ws.close_overlay(window, cx)));
    }

    fn copy(&self, text: String, title: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        notify(info, title, text, window, cx);
    }
}

fn setting(title: &'static str, text: impl Into<SharedString>, control: impl IntoElement, p: &Pal) -> Div {
    h_flex()
        .gap_6()
        .child(v_flex().flex_1().min_w_0().gap(px(2.)).child(div().font_weight(FontWeight::MEDIUM).child(title)).child(div().text_size(px(12.)).text_color(p.text2).child(text.into())))
        .child(div().flex_none().child(control))
}

impl Render for Setup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let content = match self.page {
            Page::Welcome => self.welcome(&p, cx),
            Page::General => self.general(&p, cx),
            Page::Certificate => self.certificate(&p, cx),
            Page::Decryption => self.decryption(&p, cx),
            Page::Devices => self.devices(&p, cx),
            Page::Protobuf => self.protobuf(&p, cx),
            Page::Updates => self.updates(&p, cx),
            Page::About => self.about(&p, cx),
        };
        let nav = PAGES.map(|(page, name, title)| {
            let on = page == self.page;
            h_flex()
                .id(title)
                .role(Role::Tab)
                .aria_label(title)
                .aria_selected(on)
                .h(px(32.))
                .px_3()
                .gap_3()
                .rounded(px(6.))
                .cursor_pointer()
                .text_color(if on { p.text } else { p.text2 })
                .when(on, |el| el.bg(p.selected).font_weight(FontWeight::MEDIUM))
                .when(!on, |el| el.hover(|s| s.bg(p.hover)))
                .child(glyph(name, 15., if on { p.accent_text } else { p.text3 }))
                .child(title)
                .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
        });
        let body = h_flex()
            .size_full()
            .items_stretch()
            .child(v_flex().w(px(190.)).h_full().flex_none().p_2().gap(px(2.)).border_r_1().border_color(p.border).children(nav))
            .child(div().flex_1().min_w_0().h_full().child(div().id(("page", self.page as usize)).size_full().child(div().p_6().child(content)).overflow_y_scrollbar()));
        sheet("setup", "settings", "Setup & settings", size(px(860.), px(620.)), div(), body, cx.listener(|this, _, window, cx| this.close(window, cx)), cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the one of GPUI would hide it
    use core::prelude::v1::test;

    #[test]
    fn host_lists_accept_lines_and_commas() {
        assert_eq!(hosts(" a.com, b.com\n\n*.c.net\na.com"), ["a.com", "b.com", "*.c.net"]);
        assert!(hosts(" \n,").is_empty());
    }

    #[test]
    fn a_phone_address_becomes_a_picture() {
        assert!(qr_image("http://192.168.1.20:9090/cert.pem").is_some());
    }
}
