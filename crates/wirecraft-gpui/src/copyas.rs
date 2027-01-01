//! "Copy as …" code generators for a captured request.

use wirecraft_core::store::{Flow, Headers};

use crate::format::full_url;

pub const FORMATS: [(Format, &str); 6] = [
    (Format::Curl, "cURL"),
    (Format::Fetch, "fetch (JavaScript)"),
    (Format::Python, "Python requests"),
    (Format::Go, "Go net/http"),
    (Format::Reqwest, "Rust reqwest"),
    (Format::Httpie, "HTTPie"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Curl,
    Fetch,
    Python,
    Go,
    Reqwest,
    Httpie,
}

/// Headers that the client library or transport sets on its own.
const SKIP: [&str; 7] = ["host", "content-length", "connection", "accept-encoding", "transfer-encoding", "proxy-connection", "keep-alive"];

fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// A JSON string literal, which is also valid JavaScript, Python, Go and Rust for the text found in requests.
fn js(s: &str) -> String {
    serde_json::Value::from(s).to_string()
}

fn lines<'a>(h: impl Iterator<Item = &'a (String, String)>, f: impl Fn(&str, &str) -> String, sep: &str) -> String {
    h.map(|(k, v)| f(k, v)).collect::<Vec<_>>().join(sep)
}

pub fn copy_as(fmt: Format, f: &Flow) -> String {
    let url = full_url(&f.summary);
    let m = f.summary.method.as_str();
    let h: Headers = f.req_headers.iter().filter(|(k, _)| !k.starts_with(':') && !SKIP.iter().any(|s| k.eq_ignore_ascii_case(s))).cloned().collect();
    let decoded = wirecraft_core::proxy::decoded_body(&f.req_body, &f.req_headers).0;
    let body = std::str::from_utf8(&decoded).ok().filter(|b| !b.is_empty());
    match fmt {
        Format::Curl => {
            let mut p = vec![format!("curl {}", sq(&url))];
            if m != "GET" || body.is_some() {
                p.push(format!("-X {m}"));
            }
            p.extend(h.iter().map(|(k, v)| format!("-H {}", sq(&format!("{k}: {v}")))));
            p.extend(body.map(|b| format!("--data-raw {}", sq(b))));
            p.push("--compressed".into());
            p.join(" \\\n  ")
        }
        Format::Fetch => {
            let mut o = vec![format!("  method: {}", js(m))];
            if !h.is_empty() {
                o.push(format!("  headers: {{\n{}\n  }}", lines(h.iter(), |k, v| format!("    {}: {}", js(k), js(v)), ",\n")));
            }
            o.extend(body.map(|b| format!("  body: {}", js(b))));
            format!("await fetch({}, {{\n{}\n}});", js(&url), o.join(",\n"))
        }
        Format::Python => {
            let mut s = format!("import requests\n\nheaders = {{\n{}\n}}\n", lines(h.iter(), |k, v| format!("    {}: {},", js(k), js(v)), "\n"));
            if let Some(b) = body {
                s += &format!("data = {}\n", js(b));
            }
            let data = if body.is_some() { ", data=data.encode()" } else { "" };
            s + &format!("\nr = requests.request({}, {}, headers=headers{data})\nprint(r.status_code, r.text)", js(m), js(&url))
        }
        Format::Go => format!(
            "package main\n\nimport (\n\t\"fmt\"\n\t\"io\"\n\t\"net/http\"\n\t\"strings\"\n)\n\nfunc main() {{\n\tbody := strings.NewReader({})\n\treq, err := http.NewRequest({}, {}, body)\n\tif err != nil {{\n\t\tpanic(err)\n\t}}\n{}\tresp, err := http.DefaultClient.Do(req)\n\tif err != nil {{\n\t\tpanic(err)\n\t}}\n\tdefer resp.Body.Close()\n\tout, _ := io.ReadAll(resp.Body)\n\tfmt.Println(resp.Status, string(out))\n}}",
            js(body.unwrap_or("")),
            js(m),
            js(&url),
            lines(h.iter(), |k, v| format!("\treq.Header.Set({}, {})\n", js(k), js(v)), ""),
        ),
        Format::Reqwest => format!(
            "let client = reqwest::Client::new();\nlet resp = client\n    .request(reqwest::Method::from_bytes(b{})?, {})\n{}{}    .send()\n    .await?;\nprintln!(\"{{}} {{}}\", resp.status(), resp.text().await?);",
            js(m),
            js(&url),
            lines(h.iter(), |k, v| format!("    .header({}, {})\n", js(k), js(v)), ""),
            body.map(|b| format!("    .body({})\n", js(b))).unwrap_or_default(),
        ),
        Format::Httpie => {
            let mut p = vec![format!("http {m} {}", sq(&url))];
            p.extend(h.iter().map(|(k, v)| sq(&format!("{k}:{v}"))));
            let cmd = p.join(" \\\n  ");
            body.map(|b| format!("printf %s {} | {cmd}", sq(b))).unwrap_or(cmd)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;

    fn flow() -> Flow {
        Flow {
            summary: crate::format::tests::flow("POST", "api.test", "/a?b=1", Some(200)),
            req_headers: vec![("Host".into(), "api.test".into()), (":path".into(), "/a".into()), ("X-Q".into(), "it's".into())],
            req_body: Bytes::from_static(b"{\"a\":\"it's\"}"),
            req_body_truncated: false,
            status_text: None,
            resp_http_version: None,
            resp_headers: vec![],
            resp_body: Bytes::new(),
            resp_body_truncated: false,
            resp_trailers: vec![],
            timing: Default::default(),
            tls: None,
            ws: vec![],
        }
    }

    #[test]
    fn curl_quotes_and_skips_transport_headers() {
        assert_eq!(
            copy_as(Format::Curl, &flow()),
            "curl 'https://api.test/a?b=1' \\\n  -X POST \\\n  -H 'X-Q: it'\\''s' \\\n  --data-raw '{\"a\":\"it'\\''s\"}' \\\n  --compressed"
        );
    }

    #[test]
    fn every_format_has_url_header_and_body() {
        for (fmt, name) in FORMATS {
            let s = copy_as(fmt, &flow());
            assert!(s.contains("https://api.test/a?b=1") && s.contains("X-Q") && !s.contains("Host"), "{name}: {s}");
        }
    }
}
