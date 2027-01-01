//! Text helpers shared by the table, the inspector and the clipboard.

use wirecraft_core::store::Headers;
use wirecraft_core::{FlowState, FlowSummary};

pub fn bytes(n: u64) -> String {
    let f = n as f64;
    if n < 1024 {
        format!("{n} B")
    } else if n < 10 * 1024 {
        format!("{:.1} KB", f / 1024.0)
    } else if n < 1 << 20 {
        format!("{:.0} KB", f / 1024.0)
    } else if n < 1 << 30 {
        format!("{:.1} MB", f / 1048576.0)
    } else {
        format!("{:.2} GB", f / 1073741824.0)
    }
}

pub fn duration(ms: Option<f64>) -> String {
    match ms {
        None => "—".into(),
        Some(ms) if ms < 1000.0 => format!("{ms:.0} ms"),
        Some(ms) if ms < 60_000.0 => format!("{:.2} s", ms / 1000.0),
        Some(ms) => format!("{}m {:.0}s", (ms / 60_000.0) as u64, (ms % 60_000.0) / 1000.0),
    }
}

/// 12345 → "12,345"
pub fn int(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Short count for chips: 1234 → "1.2k"
pub fn count(n: usize) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..10_000 => format!("{:.1}k", n as f64 / 1000.0),
        _ => format!("{}k", n / 1000),
    }
}

fn local(epoch_ms: f64) -> Option<chrono::DateTime<chrono::Local>> {
    chrono::DateTime::from_timestamp_millis(epoch_ms as i64).map(|d| d.with_timezone(&chrono::Local))
}

pub fn clock(epoch_ms: f64) -> String {
    local(epoch_ms).map(|d| d.format("%H:%M:%S").to_string()).unwrap_or_default()
}

/// Time today, date otherwise.
pub fn when(epoch_ms: f64) -> String {
    let Some(d) = local(epoch_ms) else { return String::new() };
    let fmt = if d.date_naive() == chrono::Local::now().date_naive() { "%H:%M" } else { "%-d %b" };
    d.format(fmt).to_string()
}

pub fn timestamp(epoch_ms: f64) -> String {
    local(epoch_ms).map(|d| d.format("%Y-%m-%d %H:%M:%S%.3f %:z").to_string()).unwrap_or_default()
}

pub fn date(epoch_secs: i64) -> String {
    local(epoch_secs as f64 * 1000.0).map(|d| d.format("%d %b %Y").to_string()).unwrap_or_default()
}

pub fn full_url(f: &FlowSummary) -> String {
    if f.method == "CONNECT" {
        return format!("{}:{}", f.host, f.port);
    }
    let default = if f.scheme == "https" { 443 } else { 80 };
    if f.port == default { format!("{}://{}{}", f.scheme, f.host, f.path) } else { format!("{}://{}:{}{}", f.scheme, f.host, f.port, f.path) }
}

pub fn header<'a>(h: &'a Headers, name: &str) -> Option<&'a str> {
    h.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

pub fn headers_to_text(h: &Headers) -> String {
    h.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n")
}

/// One `name: value` per line; blank lines and lines without a name are ignored.
pub fn text_to_headers(t: &str) -> Headers {
    t.lines()
        .filter_map(|l| {
            // HTTP/2 pseudo headers start with ':'
            let at = l.char_indices().skip(1).find(|(_, c)| *c == ':')?.0;
            let (k, v) = (l[..at].trim(), l[at + 1..].trim());
            (!k.is_empty()).then(|| (k.to_string(), v.to_string()))
        })
        .collect()
}

pub fn is_error(f: &FlowSummary) -> bool {
    f.state == FlowState::Error || f.status.is_some_and(|s| s >= 500)
}

pub fn status_text(code: u16) -> &'static str {
    http::StatusCode::from_u16(code).ok().and_then(|s| s.canonical_reason()).unwrap_or("")
}

/// `%41` and `+` decoded; anything malformed is left as it is.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

pub fn query_params(path: &str) -> Vec<(String, String)> {
    let Some((_, q)) = path.split_once('?') else { return vec![] };
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect()
}

/// `(name, value, attributes)`
pub fn cookies(h: &Headers, response: bool) -> Vec<(String, String)> {
    let mut out = vec![];
    for (k, v) in h {
        if response && k.eq_ignore_ascii_case("set-cookie") {
            let (first, attrs) = v.split_once(';').unwrap_or((v, ""));
            if let Some((n, val)) = first.split_once('=') {
                let attrs = attrs.trim();
                let val = if attrs.is_empty() { val.to_string() } else { format!("{val}  ·  {attrs}") };
                out.push((n.trim().to_string(), val));
            }
        } else if !response && k.eq_ignore_ascii_case("cookie") {
            out.extend(v.split(';').filter_map(|c| c.split_once('=')).map(|(n, v)| (n.trim().to_string(), v.trim().to_string())));
        }
    }
    out
}

/// Registrable-looking part of a host: `api.eu.example.co.uk` → `example.co.uk`. Addresses stay whole.
pub fn base_domain(host: &str) -> String {
    if host.parse::<std::net::IpAddr>().is_ok() || host.contains(':') {
        return host.to_string();
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() <= 2 {
        return host.to_string();
    }
    let n = parts.len();
    let second_level = parts[n - 1].len() == 2 && matches!(parts[n - 2], "co" | "com" | "net" | "org" | "gov" | "ac" | "edu");
    parts[n - if second_level { 3 } else { 2 }..].join(".")
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn flow(method: &str, host: &str, path: &str, status: Option<u16>) -> FlowSummary {
        FlowSummary {
            id: 7,
            method: method.into(),
            scheme: "https".into(),
            host: host.into(),
            port: 443,
            path: path.into(),
            http_version: "HTTP/1.1".into(),
            status,
            state: FlowState::Complete,
            kind: "JSON".into(),
            content_type: None,
            req_size: 0,
            resp_size: 0,
            started: 0.0,
            duration_ms: None,
            client: None,
            client_addr: String::new(),
            tls: true,
            xhr: false,
            error: None,
            note: None,
            req_header_count: 0,
            resp_header_count: 0,
            applied: vec![],
            ws_messages: 0,
        }
    }

    #[test]
    fn numbers() {
        assert_eq!((bytes(512).as_str(), bytes(1536).as_str(), bytes(3 << 20).as_str()), ("512 B", "1.5 KB", "3.0 MB"));
        assert_eq!((int(999).as_str(), int(1234567).as_str()), ("999", "1,234,567"));
        assert_eq!((duration(Some(12.4)).as_str(), duration(Some(1500.0)).as_str(), duration(None).as_str()), ("12 ms", "1.50 s", "—"));
    }

    #[test]
    fn headers_round_trip() {
        let h = text_to_headers(":path: /a\n\nAccept: */*\nx-time: 10:30\njunk");
        assert_eq!(h, vec![(":path".into(), "/a".into()), ("Accept".into(), "*/*".into()), ("x-time".into(), "10:30".into())]);
        assert_eq!(text_to_headers(&headers_to_text(&h)), h);
    }

    #[test]
    fn query_and_cookies() {
        assert_eq!(query_params("/a?q=hello+w%C3%B6rld&x&bad=%zz"), vec![
            ("q".into(), "hello wörld".into()),
            ("x".into(), String::new()),
            ("bad".into(), "%zz".into())
        ]);
        let h = vec![("Set-Cookie".into(), "a=1; Path=/; Secure".into()), ("cookie".into(), "b=2; c=3".into())];
        assert_eq!(cookies(&h, true), vec![("a".into(), "1  ·  Path=/; Secure".into())]);
        assert_eq!(cookies(&h, false).len(), 2);
    }

    #[test]
    fn domains() {
        for (h, want) in [("api.eu.example.co.uk", "example.co.uk"), ("a.b.example.com", "example.com"), ("localhost", "localhost"), ("10.0.0.1", "10.0.0.1")] {
            assert_eq!(base_domain(h), want);
        }
    }
}
