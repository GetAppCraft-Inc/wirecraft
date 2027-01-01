//! Best-effort lookup of the local process that owns a client connection (the table's Client column).
//! Linux: /proc/net/tcp{,6} gives the socket inode, then /proc/<pid>/fd finds its owner.
//! Windows: the system's table of TCP connections names the process of each. macOS: `lsof` does.
//! Remote devices fall back to a name derived from the User-Agent.

use std::net::SocketAddr;

#[derive(Debug, Clone)]
pub struct ClientProc {
    pub pid: u32,
    pub name: String,
}

/// Find the process on this machine whose socket is `peer` (connected to our listener on `local`).
pub fn lookup(peer: SocketAddr, local: SocketAddr) -> Option<ClientProc> {
    if !peer.ip().is_loopback() && peer.ip() != local.ip() {
        return None;
    }
    platform::lookup(peer, local)
}

/// The process that listens on `port`, for telling who is in the way. Linux has `ss` for that.
#[cfg(any(windows, target_os = "macos"))]
pub fn listener(port: u16) -> Option<ClientProc> {
    platform::listener(port)
}

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
use windows as platform;

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod platform {
    pub fn lookup(_: std::net::SocketAddr, _: std::net::SocketAddr) -> Option<super::ClientProc> {
        None
    }
}

/// Friendly app names for common process names.
pub fn pretty(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    let known = [
        ("google chrome", "Chrome"),
        ("chrome", "Chrome"),
        ("chromium", "Chromium"),
        ("firefox", "Firefox"),
        ("librewolf", "LibreWolf"),
        ("brave", "Brave"),
        ("msedge", "Edge"),
        ("microsoft edge", "Edge"),
        ("powershell", "PowerShell"),
        ("pwsh", "PowerShell"),
        ("postman", "Postman"),
        ("vivaldi", "Vivaldi"),
        ("opera", "Opera"),
        ("electron", "Electron"),
        ("code", "VS Code"),
        ("slack", "Slack"),
        ("discord", "Discord"),
        ("spotify", "Spotify"),
        ("node", "Node.js"),
        ("python", "Python"),
        ("java", "Java"),
        ("curl", "curl"),
        ("wget", "wget"),
        ("httpie", "HTTPie"),
        ("http", "HTTPie"),
        ("go", "Go"),
    ];
    for (k, v) in known {
        if n == k || n.starts_with(&format!("{k}-")) || n.starts_with(&format!("{k}.")) || (k.len() > 4 && n.starts_with(k)) {
            return v.to_string();
        }
    }
    name.to_string()
}

/// App name from a User-Agent, for when the owning process can't be found (phones, other machines).
pub fn from_user_agent(ua: &str) -> Option<String> {
    let u = ua.to_ascii_lowercase();
    let pick = |s: &str| Some(s.to_string());
    if u.starts_with("curl/") {
        return pick("curl");
    }
    if u.starts_with("wget/") {
        return pick("wget");
    }
    if u.starts_with("httpie/") {
        return pick("HTTPie");
    }
    if u.starts_with("python-requests") || u.starts_with("python-urllib") || u.starts_with("python-httpx") || u.starts_with("aiohttp") {
        return pick("Python");
    }
    if u.starts_with("go-http-client") {
        return pick("Go");
    }
    if u.starts_with("node") || u.starts_with("undici") || u.starts_with("axios") {
        return pick("Node.js");
    }
    if u.starts_with("okhttp") {
        return pick("Android app");
    }
    if u.contains("cfnetwork") {
        return ua.split('/').next().map(|s| s.to_string());
    }
    if u.contains("edg/") {
        return pick("Edge");
    }
    if u.contains("firefox/") {
        return pick("Firefox");
    }
    if u.contains("chrome/") {
        return pick("Chrome");
    }
    if u.contains("safari/") {
        return pick("Safari");
    }
    ua.split(['/', ' ']).next().filter(|s| !s.is_empty()).map(|s| s.to_string())
}

#[cfg(windows)]
mod windows {
    use super::ClientProc;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_CLASS, TCP_TABLE_OWNER_PID_CONNECTIONS, TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};

    struct Row {
        local: SocketAddr,
        remote_port: u16,
        pid: u32,
    }

    pub fn lookup(peer: SocketAddr, local: SocketAddr) -> Option<ClientProc> {
        let ip = peer.ip().to_canonical();
        // the client's end of the connection: its own address is our peer
        let pid = rows(TCP_TABLE_OWNER_PID_CONNECTIONS).find(|r| r.local.port() == peer.port() && r.remote_port == local.port() && r.local.ip().to_canonical() == ip)?.pid;
        Some(ClientProc { pid, name: name(pid)? })
    }

    pub fn listener(port: u16) -> Option<ClientProc> {
        let pid = rows(TCP_TABLE_OWNER_PID_LISTENER).find(|r| r.local.port() == port)?.pid;
        Some(ClientProc { pid, name: name(pid).unwrap_or_else(|| "a system service".into()) })
    }

    fn rows(class: TCP_TABLE_CLASS) -> impl Iterator<Item = Row> {
        let port = |p: u32| u16::from_be(p as u16);
        let v4 = table::<MIB_TCPROW_OWNER_PID>(AF_INET, class).into_iter().map(move |r| Row {
            local: (IpAddr::V4(Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes())), port(r.dwLocalPort)).into(),
            remote_port: port(r.dwRemotePort),
            pid: r.dwOwningPid,
        });
        let v6 = table::<MIB_TCP6ROW_OWNER_PID>(AF_INET6, class).into_iter().map(move |r| Row {
            local: (IpAddr::V6(Ipv6Addr::from(r.ucLocalAddr)), port(r.dwLocalPort)).into(),
            remote_port: port(r.dwRemotePort),
            pid: r.dwOwningPid,
        });
        v4.chain(v6)
    }

    /// `T` has to be the row type that belongs to `family`.
    fn table<T: Copy>(family: u16, class: TCP_TABLE_CLASS) -> Vec<T> {
        let mut size = 16 << 10;
        // the table can grow between asking for its size and reading it
        for _ in 0..5 {
            // u64 keeps the buffer aligned for every row type
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            // SAFETY: `buf` is writable for `size` bytes, and `size` is updated to what is needed
            let r = unsafe { GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, family.into(), class, 0) };
            if r == ERROR_INSUFFICIENT_BUFFER {
                size += 4 << 10;
                continue;
            }
            if r != NO_ERROR {
                break;
            }
            // SAFETY: the call succeeded, so the buffer starts with a count followed by that many rows; both row
            // types consist of u32 and bytes, and so follow the count without padding
            return unsafe {
                let n = *buf.as_ptr().cast::<u32>() as usize;
                let first = buf.as_ptr().cast::<u8>().add(size_of::<u32>()).cast::<T>();
                let fits = (buf.len() * 8 - size_of::<u32>()) / size_of::<T>();
                (0..n.min(fits)).map(|i| first.add(i).read_unaligned()).collect()
            };
        }
        vec![]
    }

    /// The program's file name without `.exe`.
    fn name(pid: u32) -> Option<String> {
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: the handle is checked before use and closed once; `len` is the size of `buf` in characters
        let ok = unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(h);
            ok
        };
        let path = (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))?;
        let file = path.rsplit('\\').next()?;
        let stem = file.len().checked_sub(4).filter(|i| file.is_char_boundary(*i) && file[*i..].eq_ignore_ascii_case(".exe"));
        Some(file[..stem.unwrap_or(file.len())].to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn finds_this_process_on_both_ends() {
            for ip in ["127.0.0.1", "::1"] {
                let Ok(l) = std::net::TcpListener::bind((ip, 0)) else { continue };
                let local = l.local_addr().unwrap();
                let c = std::net::TcpStream::connect(local).unwrap();
                let found = lookup(c.local_addr().unwrap(), local).unwrap();
                assert_eq!(found.pid, std::process::id(), "{ip}");
                assert!(found.name.starts_with("wirecraft_core"), "{}", found.name);
                assert_eq!(listener(local.port()).unwrap().pid, std::process::id());
            }
        }
    }
}

#[cfg(any(target_os = "macos", test))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod macos {
    use super::ClientProc;
    use std::net::SocketAddr;

    pub fn lookup(peer: SocketAddr, local: SocketAddr) -> Option<ClientProc> {
        let ends = format!(":{}->", peer.port());
        let to = format!(":{}", local.port());
        find(&lsof(peer.port(), "ESTABLISHED")?, |n| n.contains(&ends) && n.ends_with(&to))
    }

    pub fn listener(port: u16) -> Option<ClientProc> {
        find(&lsof(port, "LISTEN")?, |_| true)
    }

    fn lsof(port: u16, state: &str) -> Option<String> {
        let out = std::process::Command::new("/usr/sbin/lsof").args(["-nP", "+c", "0", &format!("-iTCP:{port}"), &format!("-sTCP:{state}"), "-Fpcn"]).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The first process with a connection that `is` the wanted one. `lsof -F` prints one field per line, named by its
    /// first letter: p(id) and c(ommand) once per process, n(ame) per connection.
    pub(super) fn find(out: &str, is: impl Fn(&str) -> bool) -> Option<ClientProc> {
        let (mut pid, mut name) = (0, "");
        for l in out.lines().filter(|l| l.is_char_boundary(1)) {
            match l.split_at(1) {
                ("p", v) => pid = v.parse().ok()?,
                ("c", v) => name = v,
                ("n", v) if is(v) => return Some(ClientProc { pid, name: name.replace("\\x20", " ") }),
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_friendly() {
        for (raw, nice) in [("chrome", "Chrome"), ("Google Chrome Helper", "Chrome"), ("msedgewebview2", "Edge"), ("pwsh", "PowerShell"), ("python3.13", "Python"), ("MyApp", "MyApp")] {
            assert_eq!(pretty(raw), nice);
        }
    }

    #[test]
    fn lsof_output_names_the_client_not_the_proxy() {
        let out = "p10\ncwirecraft\nf9\nn127.0.0.1:9090->127.0.0.1:50123\np77\ncGoogle\\x20Chrome\nf20\nn127.0.0.1:50123->127.0.0.1:9090\n";
        let p = macos::find(out, |n| n.contains(":50123->") && n.ends_with(":9090")).unwrap();
        assert_eq!((p.pid, p.name.as_str()), (77, "Google Chrome"));
        assert!(macos::find(out, |n| n.contains(":1->")).is_none());
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::ClientProc;
    use std::net::{IpAddr, SocketAddr};

    pub fn lookup(peer: SocketAddr, local: SocketAddr) -> Option<ClientProc> {
        let inode = find_inode(peer, local)?;
        let needle = format!("socket:[{inode}]");
        for entry in std::fs::read_dir("/proc").ok()?.flatten() {
            let pid: u32 = match entry.file_name().to_str().and_then(|s| s.parse().ok()) {
                Some(p) => p,
                None => continue,
            };
            let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else { continue };
            for fd in fds.flatten() {
                if let Ok(target) = std::fs::read_link(fd.path())
                    && target.as_os_str() == needle.as_str() {
                        return Some(ClientProc { pid, name: process_name(pid) });
                    }
            }
        }
        None
    }

    fn process_name(pid: u32) -> String {
        // prefer the executable's basename; `comm` is truncated to 15 chars and often a thread name
        if let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe"))
            && let Some(n) = exe.file_name().and_then(|s| s.to_str()) {
                return n.to_string();
            }
        std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|s| s.trim().to_string()).unwrap_or_else(|_| pid.to_string())
    }

    /// The client's socket appears with local = peer address and remote = our listener.
    fn find_inode(peer: SocketAddr, local: SocketAddr) -> Option<u64> {
        for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
            let Ok(txt) = std::fs::read_to_string(file) else { continue };
            for line in txt.lines().skip(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() < 10 {
                    continue;
                }
                let (Some(l), Some(r)) = (parse_addr(cols[1]), parse_addr(cols[2])) else { continue };
                if l.1 == peer.port() && r.1 == local.port() && same_ip(l.0, peer.ip()) {
                    return cols[9].parse().ok();
                }
            }
        }
        None
    }

    fn same_ip(a: IpAddr, b: IpAddr) -> bool {
        let norm = |ip: IpAddr| match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(v6)),
            v4 => v4,
        };
        norm(a) == norm(b)
    }

    fn parse_addr(s: &str) -> Option<(IpAddr, u16)> {
        let (ip, port) = s.split_once(':')?;
        let port = u16::from_str_radix(port, 16).ok()?;
        let ip = if ip.len() == 8 {
            let n = u32::from_str_radix(ip, 16).ok()?;
            IpAddr::from(n.to_le_bytes())
        } else {
            let mut b = [0u8; 16];
            for i in 0..4 {
                let w = u32::from_str_radix(&ip[i * 8..i * 8 + 8], 16).ok()?;
                b[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
            }
            IpAddr::from(b)
        };
        Some((ip, port))
    }
}
