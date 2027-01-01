//! The system's proxy setting: GNOME, KDE, Windows and macOS.
//!
//! What was set before is read by [`snapshot`] and put back by [`disable`], where the system allows that.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemProxy {
    pub supported: bool,
    pub backend: String,
    /// The system's traffic goes to us.
    pub enabled: bool,
}

/// Blocking, like everything here.
pub fn status(port: u16) -> SystemProxy {
    platform::status(port)
}

/// What the system uses now, in a form only [`disable`] understands.
pub fn snapshot() -> Option<Value> {
    platform::snapshot()
}

pub fn enable(port: u16, bypass: &str) -> Result<SystemProxy, String> {
    let bypass: Vec<&str> = bypass.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).collect();
    platform::enable(port, &bypass)?;
    Ok(status(port))
}

/// Switch it off, and back to `before` if there was something.
pub fn disable(port: u16, before: Option<&Value>) -> Result<SystemProxy, String> {
    platform::disable(before)?;
    Ok(status(port))
}

#[cfg(windows)]
use windows as platform;

#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(not(any(windows, target_os = "macos")))]
use linux as platform;

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::Networking::WinInet::{INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED, InternetSetOptionW};
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};

    const INTERNET_SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    const TEXTS: [&str; 3] = ["ProxyServer", "ProxyOverride", "AutoConfigURL"];

    pub fn status(port: u16) -> SystemProxy {
        let k = Key(INTERNET_SETTINGS);
        SystemProxy { supported: true, backend: "Windows".into(), enabled: k.number("ProxyEnable") == Some(1) && k.text("ProxyServer") == Some(server(port)) }
    }

    pub fn snapshot() -> Option<Value> {
        Some(Key(INTERNET_SETTINGS).snapshot())
    }

    pub fn enable(port: u16, bypass: &[&str]) -> Result<(), String> {
        Key(INTERNET_SETTINGS).enable(port, bypass)?;
        announce();
        Ok(())
    }

    pub fn disable(before: Option<&Value>) -> Result<(), String> {
        Key(INTERNET_SETTINGS).disable(before)?;
        announce();
        Ok(())
    }

    /// Running programs read the settings again.
    fn announce() {
        for option in [INTERNET_OPTION_SETTINGS_CHANGED, INTERNET_OPTION_REFRESH] {
            // SAFETY: both options take no handle and no buffer
            unsafe { InternetSetOptionW(std::ptr::null(), option, std::ptr::null(), 0) };
        }
    }

    fn server(port: u16) -> String {
        format!("127.0.0.1:{port}")
    }

    /// Windows separates hosts with semicolons and knows wildcards, but not networks such as 169.254/16.
    fn override_list(bypass: &[&str]) -> String {
        let mut v: Vec<String> = bypass
            .iter()
            .map(|h| match h.split_once('/') {
                Some((net, bits)) => {
                    let keep = bits.parse::<usize>().unwrap_or(0) / 8;
                    let parts: Vec<&str> = net.split('.').take(keep).collect();
                    if (1..4).contains(&keep) && parts.len() == keep { format!("{}.*", parts.join(".")) } else { h.to_string() }
                }
                None if h.contains(':') && !h.starts_with('[') => format!("[{h}]"),
                None => h.to_string(),
            })
            .collect();
        // Windows leaves this computer out by itself, unless it is told not to
        if !bypass.iter().any(|h| *h == "localhost" || h.starts_with("127.")) {
            v.push("<-loopback>".into());
        }
        v.join(";")
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// A key below HKEY_CURRENT_USER.
    struct Key<'a>(&'a str);

    impl Key<'_> {
        fn number(&self, name: &str) -> Option<u32> {
            let (mut v, mut size) = (0u32, 4u32);
            // SAFETY: the strings end in zero, and the buffer is as large as `size` says
            let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(self.0).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut v).cast(), &mut size) };
            (r == ERROR_SUCCESS).then_some(v)
        }

        fn text(&self, name: &str) -> Option<String> {
            let (key, name) = (wide(self.0), wide(name));
            let mut size = 0u32;
            // SAFETY: as above; the first call only asks for the size in bytes
            unsafe {
                if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != ERROR_SUCCESS {
                    return None;
                }
                let mut buf = vec![0u16; (size as usize).div_ceil(2)];
                if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) != ERROR_SUCCESS {
                    return None;
                }
                let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
                Some(String::from_utf16_lossy(&buf[..end]))
            }
        }

        fn set_number(&self, name: &str, v: u32) -> Result<(), String> {
            // SAFETY: the data is four bytes, as said
            check(name, unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(self.0).as_ptr(), wide(name).as_ptr(), REG_DWORD, (&raw const v).cast(), 4) })
        }

        /// `None` removes it.
        fn set_text(&self, name: &str, v: Option<&str>) -> Result<(), String> {
            let (key, wide_name) = (wide(self.0), wide(name));
            // SAFETY: every string ends in zero, and the size counts that zero
            let r = unsafe {
                match v.map(wide) {
                    Some(v) => RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), wide_name.as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32),
                    None => match RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), wide_name.as_ptr()) {
                        ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
                        r => r,
                    },
                }
            };
            check(name, r)
        }

        fn snapshot(&self) -> Value {
            let mut v = serde_json::json!({ "ProxyEnable": self.number("ProxyEnable").unwrap_or(0) });
            for name in TEXTS {
                v[name] = self.text(name).into();
            }
            v
        }

        fn enable(&self, port: u16, bypass: &[&str]) -> Result<(), String> {
            self.set_text("ProxyServer", Some(&server(port)))?;
            self.set_text("ProxyOverride", Some(&override_list(bypass)))?;
            // a configuration script would win over the proxy
            self.set_text("AutoConfigURL", None)?;
            self.set_number("ProxyEnable", 1)
        }

        fn disable(&self, before: Option<&Value>) -> Result<(), String> {
            // somebody set another proxy meanwhile: that is theirs to keep
            if self.text("ProxyServer").is_some_and(|s| !s.starts_with("127.0.0.1:")) {
                return Ok(());
            }
            self.set_number("ProxyEnable", before.and_then(|b| b["ProxyEnable"].as_u64()).unwrap_or(0) as u32)?;
            for name in TEXTS {
                self.set_text(name, before.and_then(|b| b[name].as_str()))?;
            }
            Ok(())
        }
    }

    fn check(name: &str, r: u32) -> Result<(), String> {
        if r == ERROR_SUCCESS { Ok(()) } else { Err(format!("Windows didn't let WireCraft change {name}: {}", std::io::Error::from_raw_os_error(r as i32))) }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows_sys::Win32::System::Registry::RegDeleteTreeW;

        /// On a key of its own: the real one would take the developer's computer offline.
        #[test]
        fn the_old_settings_come_back() {
            let path = format!(r"Software\WireCraft-test-{}", std::process::id());
            let k = Key(&path);
            k.set_number("ProxyEnable", 1).unwrap();
            k.set_text("ProxyServer", Some("proxy.corp:8080")).unwrap();
            k.set_text("AutoConfigURL", Some("http://corp/p.pac")).unwrap();
            let before = k.snapshot();
            k.enable(9090, &["localhost", "169.254/16"]).unwrap();
            assert_eq!((k.number("ProxyEnable"), k.text("ProxyServer").as_deref(), k.text("AutoConfigURL")), (Some(1), Some("127.0.0.1:9090"), None));
            assert_eq!(k.text("ProxyOverride").as_deref(), Some("localhost;169.254.*"));
            k.disable(Some(&before)).unwrap();
            assert_eq!(k.snapshot(), before);

            // without anything to go back to it is simply off; a proxy that somebody else set stays
            k.enable(9090, &[]).unwrap();
            k.disable(None).unwrap();
            assert_eq!((k.number("ProxyEnable"), k.text("ProxyServer")), (Some(0), None));
            k.set_text("ProxyServer", Some("other:1")).unwrap();
            k.set_number("ProxyEnable", 1).unwrap();
            k.disable(None).unwrap();
            assert_eq!(k.number("ProxyEnable"), Some(1));
            // SAFETY: a key that only this test uses
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&path).as_ptr()) };
        }

        #[test]
        fn hosts_are_written_the_way_windows_reads_them() {
            assert_eq!(override_list(&["localhost", "127.0.0.1", "::1", "*.local", "10/8"]), "localhost;127.0.0.1;[::1];*.local;10.*");
            assert_eq!(override_list(&["*.local"]), "*.local;<-loopback>");
        }
    }
}

#[cfg(any(target_os = "macos", test))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod macos {
    use super::*;
    use crate::system::run;
    use serde_json::json;

    /// The name in `networksetup -get…` and `-set…` of both kinds.
    const KINDS: [&str; 2] = ["webproxy", "securewebproxy"];

    fn ask(args: &[&str]) -> Result<String, String> {
        match run("/usr/sbin/networksetup", args) {
            Some((true, out)) => Ok(out),
            Some((false, out)) => Err(out.trim().to_string()),
            None => Err("networksetup not found".into()),
        }
    }

    /// Wi-Fi, Ethernet and so on; switched-off ones are marked with an asterisk.
    pub(super) fn services(out: &str) -> Vec<String> {
        out.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('*')).map(Into::into).collect()
    }

    /// Whether it is on, the server and the port.
    pub(super) fn parse(out: &str) -> (bool, String, u16) {
        let field = |k: &str| out.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).map_or("", str::trim);
        (field("Enabled") == "Yes", field("Server").into(), field("Port").parse().unwrap_or(0))
    }

    fn all() -> Result<Vec<String>, String> {
        Ok(services(&ask(&["-listallnetworkservices"])?))
    }

    pub fn status(port: u16) -> SystemProxy {
        let on = |s: &String| ask(&["-getwebproxy", s]).map(|o| parse(&o)).is_ok_and(|(on, server, p)| on && server == "127.0.0.1" && p == port);
        SystemProxy { supported: true, backend: "macOS".into(), enabled: all().is_ok_and(|a| a.iter().any(on)) }
    }

    pub fn snapshot() -> Option<Value> {
        let services = all().ok()?;
        Some(services.iter().map(|s| {
            let mut v = json!({ "service": s });
            for k in KINDS {
                if let Ok(out) = ask(&[&format!("-get{k}"), s]) {
                    v[k] = json!(parse(&out));
                }
            }
            // without any, a sentence says so
            let bypass = ask(&["-getproxybypassdomains", s]).unwrap_or_default();
            v["bypass"] = bypass.lines().filter(|l| !l.contains(' ')).collect();
            v
        }).collect())
    }

    pub fn enable(port: u16, bypass: &[&str]) -> Result<(), String> {
        for s in all()? {
            for k in KINDS {
                ask(&[&format!("-set{k}"), &s, "127.0.0.1", &port.to_string()])?;
            }
            set_bypass(&s, bypass)?;
        }
        Ok(())
    }

    fn set_bypass(service: &str, hosts: &[&str]) -> Result<(), String> {
        let mut args = vec!["-setproxybypassdomains", service];
        args.extend(if hosts.is_empty() { &["Empty"][..] } else { hosts });
        ask(&args).map(|_| ())
    }

    pub fn disable(before: Option<&Value>) -> Result<(), String> {
        for s in all()? {
            let old = before.and_then(|b| b.as_array()?.iter().find(|o| o["service"] == s.as_str()));
            for k in KINDS {
                let was: Option<(bool, String, u16)> = old.and_then(|o| serde_json::from_value(o[k].clone()).ok());
                match was {
                    Some((on, server, port)) if !server.is_empty() => {
                        ask(&[&format!("-set{k}"), &s, &server, &port.to_string()])?;
                        ask(&[&format!("-set{k}state"), &s, if on { "on" } else { "off" }])?;
                    }
                    _ => {
                        ask(&[&format!("-set{k}state"), &s, "off"])?;
                    }
                }
            }
            if let Some(hosts) = old.and_then(|o| o["bypass"].as_array()) {
                set_bypass(&s, &hosts.iter().filter_map(Value::as_str).collect::<Vec<_>>())?;
            }
        }
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod linux {
    use super::*;
    use crate::system::{has, run};

    const GNOME: &str = "org.gnome.system.proxy";

    fn gsettings(args: &[&str]) -> Option<String> {
        run("gsettings", args).filter(|(ok, _)| *ok).map(|(_, s)| s.trim().trim_matches('\'').to_string())
    }

    fn kde_tool() -> Option<&'static str> {
        let de = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_lowercase();
        ["kwriteconfig6", "kwriteconfig5"].into_iter().find(|c| de.contains("kde") && has(c))
    }

    pub fn status(port: u16) -> SystemProxy {
        if kde_tool().is_some() {
            let text = std::fs::read_to_string(dirs::config_dir().unwrap_or_default().join("kioslaverc")).unwrap_or_default();
            return SystemProxy { supported: true, backend: "KDE".into(), enabled: text.contains("ProxyType=1") && text.contains(&format!("127.0.0.1 {port}")) };
        }
        if !has("gsettings") {
            return SystemProxy { supported: false, backend: "Unsupported".into(), enabled: false };
        }
        let get = |schema: &str, key: &str| gsettings(&["get", schema, key]).unwrap_or_default();
        let http = format!("{GNOME}.http");
        let ours = get(&http, "port") == port.to_string() && ["127.0.0.1", "localhost"].contains(&get(&http, "host").as_str());
        SystemProxy { supported: true, backend: "GNOME".into(), enabled: get(GNOME, "mode") == "manual" && ours }
    }

    pub fn snapshot() -> Option<Value> {
        None
    }

    fn set_gnome(schema: &str, key: &str, val: &str) -> Result<(), String> {
        gsettings(&["set", schema, key, val]).map(|_| ()).ok_or_else(|| format!("gsettings set {schema} {key} failed"))
    }

    fn set_kde(tool: &str, values: &[(&str, &str)]) -> Result<(), String> {
        for (key, val) in values {
            run(tool, &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, val]).filter(|(ok, _)| *ok).ok_or_else(|| format!("{tool} failed"))?;
        }
        let _ = run("dbus-send", &["--type=signal", "/KIO/Scheduler", "org.kde.KIO.Scheduler.reparseSlaveConfiguration", "string:"]);
        Ok(())
    }

    pub fn enable(port: u16, bypass: &[&str]) -> Result<(), String> {
        if let Some(tool) = kde_tool() {
            let server = format!("http://127.0.0.1 {port}");
            return set_kde(tool, &[("httpProxy", &server), ("httpsProxy", &server), ("NoProxyFor", &bypass.join(", ")), ("ProxyType", "1")]);
        }
        if !has("gsettings") {
            return Err("WireCraft can't set the system proxy on this desktop yet".into());
        }
        for s in ["http", "https"].map(|s| format!("{GNOME}.{s}")) {
            set_gnome(&s, "host", "127.0.0.1")?;
            set_gnome(&s, "port", &port.to_string())?;
        }
        let list: Vec<String> = bypass.iter().map(|s| format!("'{s}'")).collect();
        set_gnome(GNOME, "ignore-hosts", &format!("[{}]", list.join(", ")))?;
        set_gnome(GNOME, "mode", "manual")
    }

    pub fn disable(_: Option<&Value>) -> Result<(), String> {
        match kde_tool() {
            Some(tool) => set_kde(tool, &[("ProxyType", "0")]),
            None => set_gnome(GNOME, "mode", "none"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::macos;

    #[test]
    fn networksetup_is_understood() {
        let list = "An asterisk (*) denotes that a network service is disabled.\nWi-Fi\n*Bluetooth PAN\nUSB 10/100 LAN\n";
        assert_eq!(macos::services(list), ["Wi-Fi", "USB 10/100 LAN"]);
        assert_eq!(macos::parse("Enabled: Yes\nServer: proxy.corp\nPort: 8080\nAuthenticated Proxy Enabled: 0\n"), (true, "proxy.corp".into(), 8080));
        assert_eq!(macos::parse("Enabled: No\nServer: \nPort: 0\n"), (false, String::new(), 0));
    }
}
