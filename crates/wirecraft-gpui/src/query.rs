//! Filter query language: `status:5xx host:*.api.com method:POST,PUT body:"timeout" -type:img size:>10kb`
//!
//! A leading `-` or `!` negates a term. Bare words match anywhere in the URL. Terms are ANDed.

use std::collections::{HashMap, HashSet};

use wirecraft_core::{FlowState, FlowSummary};

use crate::format::full_url;

#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub neg: bool,
    /// Canonical key; `None` for bare words.
    pub key: Option<&'static str>,
    pub op: Op,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Colon,
    Eq,
    Gt,
    Lt,
    Ge,
    Le,
}

impl Op {
    fn cmp(self, a: f64, b: f64) -> bool {
        match self {
            Op::Gt => a > b,
            Op::Lt => a < b,
            Op::Ge => a >= b,
            Op::Le => a <= b,
            Op::Colon | Op::Eq => a == b,
        }
    }

    /// `size:10kb` means "at least".
    fn at_least(self) -> Self {
        if self == Op::Colon { Op::Ge } else { self }
    }
}

impl Term {
    /// Back to text, in the shortest form that parses to the same term.
    pub fn to_query(&self) -> String {
        let neg = if self.neg { "-" } else { "" };
        let op = match (self.key, self.op) {
            (None, _) => "",
            (_, Op::Colon) => ":",
            (_, Op::Eq) => "=",
            (_, Op::Gt) => ":>",
            (_, Op::Lt) => ":<",
            (_, Op::Ge) => ":>=",
            (_, Op::Le) => ":<=",
        };
        let q = if self.value.contains(char::is_whitespace) { "\"" } else { "" };
        format!("{neg}{}{op}{q}{}{q}", self.key.unwrap_or(""), self.value)
    }
}

pub fn canonical(key: &str) -> Option<&'static str> {
    Some(match key.to_ascii_lowercase().as_str() {
        "status" | "s" | "code" => "status",
        "host" | "h" | "domain" => "host",
        "method" | "m" => "method",
        "path" | "p" => "path",
        "url" | "u" => "url",
        "type" | "t" | "kind" => "type",
        "client" | "app" | "c" => "client",
        "body" | "b" => "body",
        "size" => "size",
        "dur" | "duration" | "time" => "dur",
        "scheme" => "scheme",
        "is" => "is",
        "id" => "id",
        _ => return None,
    })
}

/// An example value and its description.
type Example = (&'static str, &'static str);

/// Key, what it filters, and example values offered by the autocomplete.
pub const KEY_HELP: &[(&str, &str, &[Example])] = &[
    (
        "status",
        "response status code or class",
        &[
            ("5xx", "Server errors"),
            ("4xx", "Client errors"),
            ("3xx", "Redirects"),
            ("2xx", "Success"),
            ("404", "Not Found"),
            ("500", "Internal Server Error"),
            ("pending", "No response yet"),
        ],
    ),
    ("method", "HTTP method, comma-separated", &[("GET", ""), ("POST", ""), ("PUT", ""), ("PATCH", ""), ("DELETE", ""), ("CONNECT", "Tunnels")]),
    ("host", "host name, * wildcards", &[]),
    ("path", "path and query, * wildcards", &[]),
    (
        "type",
        "resource type",
        &[("json", ""), ("js", ""), ("css", ""), ("img", ""), ("media", ""), ("font", ""), ("html", ""), ("ws", "WebSocket"), ("grpc", ""), ("gql", "GraphQL"), ("tls", "Tunnels")],
    ),
    ("body", "text in the request or response body", &[]),
    ("client", "app or process that made the request", &[]),
    ("size", "response size, e.g. >10kb", &[(">10kb", ""), (">1mb", ""), ("<1kb", "")]),
    ("dur", "duration, e.g. >500ms", &[(">500ms", "Slow"), (">1s", "Very slow"), ("<50ms", "Fast")]),
    (
        "is",
        "flow state",
        &[
            ("error", "Failed or 5xx"),
            ("pending", "Waiting"),
            ("pinned", "Pinned rows"),
            ("live", "Open WebSockets"),
            ("tunnel", "Not decrypted"),
            ("plain", "Plain HTTP"),
        ],
    ),
];

/// Words separated by whitespace, keeping quoted runs together.
fn words(q: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = None;
    let mut quoted = false;
    for (i, c) in q.char_indices() {
        if c.is_whitespace() && !quoted {
            if let Some(s) = start.take() {
                out.push(&q[s..i]);
            }
        } else {
            if c == '"' {
                quoted = !quoted;
            }
            start.get_or_insert(i);
        }
    }
    if let Some(s) = start {
        out.push(&q[s..]);
    }
    out
}

fn take_op(s: &str) -> Option<(Op, &str)> {
    [(">=", Op::Ge), ("<=", Op::Le), (":", Op::Colon), ("=", Op::Eq), (">", Op::Gt), ("<", Op::Lt)]
        .into_iter()
        .find_map(|(t, op)| s.strip_prefix(t).map(|r| (op, r)))
}

fn unquote(v: &str) -> String {
    let v = v.strip_prefix('"').unwrap_or(v);
    v.strip_suffix('"').unwrap_or(v).to_string()
}

pub fn parse(q: &str) -> Vec<Term> {
    let mut out = vec![];
    for w in words(q) {
        let (neg, rest) = match w.strip_prefix(['-', '!']) {
            Some(r) if !r.is_empty() => (true, r),
            _ => (false, w),
        };
        let klen = rest.bytes().take_while(|b| b.is_ascii_alphabetic()).count();
        if let (Some(key), Some((mut op, mut value))) = (canonical(&rest[..klen]), take_op(&rest[klen..])) {
            // status:>=400, size:>10kb
            if op == Op::Colon
                && let Some((o, v)) = take_op(value).filter(|(o, _)| !matches!(o, Op::Colon | Op::Eq))
            {
                (op, value) = (o, v);
            }
            let value = unquote(value);
            if !value.is_empty() {
                out.push(Term { neg, key: Some(key), op, value });
            }
        } else {
            out.push(Term { neg, key: None, op: Op::Colon, value: unquote(rest) });
        }
    }
    out
}

/// Glob when the pattern has `*`, otherwise a case-insensitive substring. `*.example.com` also matches `example.com`.
fn text_match(pat: &str, text: &str, op: Op) -> bool {
    if pat.contains('*') {
        return wirecraft_core::rules::wildcard(pat, text)
            || pat.strip_prefix("*.").is_some_and(|bare| wirecraft_core::rules::wildcard(bare, text));
    }
    if op == Op::Eq { text.eq_ignore_ascii_case(pat) } else { text.to_lowercase().contains(&pat.to_lowercase()) }
}

fn split_number(v: &str) -> Option<(f64, String)> {
    let v = v.trim();
    let n = v.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
    Some((v[..n].parse().ok()?, v[n..].trim().to_ascii_lowercase()))
}

fn parse_size(v: &str) -> Option<f64> {
    let (n, unit) = split_number(v)?;
    Some(
        n * match unit.as_str() {
            "" | "b" => 1.0,
            "k" | "kb" => 1024.0,
            "m" | "mb" => 1024.0 * 1024.0,
            "g" | "gb" => 1024.0 * 1024.0 * 1024.0,
            _ => return None,
        },
    )
}

fn parse_dur(v: &str) -> Option<f64> {
    let (n, unit) = split_number(v)?;
    Some(
        n * match unit.as_str() {
            "" | "ms" => 1.0,
            "s" => 1000.0,
            "m" => 60_000.0,
            _ => return None,
        },
    )
}

#[derive(Default)]
pub struct MatchCtx {
    pub pinned: HashSet<u64>,
    /// Lower-cased needle → ids whose bodies contain it (filled in the background).
    pub body_hits: HashMap<String, HashSet<u64>>,
}

fn status_match(v: &str, op: Op, f: &FlowSummary) -> bool {
    match v.to_ascii_lowercase().as_str() {
        "pending" => return f.state == FlowState::Pending && f.status.is_none(),
        "error" | "failed" => return f.state == FlowState::Error,
        _ => {}
    }
    let Some(s) = f.status else { return false };
    if !matches!(op, Op::Colon | Op::Eq) {
        return v.trim().parse::<f64>().is_ok_and(|n| op.cmp(s as f64, n));
    }
    v.split(',').any(|p| {
        let p = p.trim().to_ascii_lowercase();
        if let Some((a, b)) = p.split_once('-')
            && let (Ok(a), Ok(b)) = (a.parse::<u16>(), b.parse::<u16>())
        {
            return s >= a && s <= b;
        }
        !p.is_empty() && s.to_string().starts_with(p.trim_end_matches('x'))
    })
}

fn type_match(v: &str, f: &FlowSummary) -> bool {
    v.split(',').any(|p| {
        let p = p.trim().to_ascii_lowercase();
        let want = match p.as_str() {
            "image" | "images" => "img",
            "graphql" => "gql",
            "websocket" => "ws",
            "fonts" => "font",
            x => x,
        };
        f.kind.eq_ignore_ascii_case(want) || (want == "xhr" && f.xhr)
    })
}

fn term_match(t: &Term, f: &FlowSummary, ctx: &MatchCtx) -> bool {
    let v = t.value.as_str();
    match t.key {
        None => full_url(f).to_lowercase().contains(&v.to_lowercase()),
        Some("status") => status_match(v, t.op, f),
        Some("host") => v.split(',').any(|p| text_match(p.trim(), &f.host, t.op)),
        Some("method") => v.split(',').any(|p| f.method.eq_ignore_ascii_case(p.trim())),
        Some("path") => text_match(v, &f.path, t.op),
        Some("url") => text_match(v, &full_url(f), t.op),
        Some("client") => text_match(v, f.client.as_deref().unwrap_or(""), t.op),
        Some("scheme") => f.scheme.eq_ignore_ascii_case(v),
        Some("id") => v.trim().parse::<f64>().is_ok_and(|n| t.op.cmp(f.id as f64, n)),
        Some("type") => type_match(v, f),
        Some("size") => parse_size(v).is_some_and(|n| t.op.at_least().cmp(f.resp_size as f64, n)),
        Some("dur") => parse_dur(v).zip(f.duration_ms).is_some_and(|(n, d)| t.op.at_least().cmp(d, n)),
        Some("body") => ctx.body_hits.get(&v.to_lowercase()).is_some_and(|s| s.contains(&f.id)),
        Some("is") => match v.to_ascii_lowercase().as_str() {
            "error" => crate::format::is_error(f),
            "pending" => f.state == FlowState::Pending,
            "pinned" => ctx.pinned.contains(&f.id),
            "live" => f.state == FlowState::Live,
            "tunnel" => f.state == FlowState::Tunnel,
            "plain" => !f.tls && f.scheme == "http",
            "tls" => f.tls,
            "xhr" => f.xhr,
            _ => false,
        },
        Some(_) => true,
    }
}

pub fn matches(terms: &[Term], f: &FlowSummary, ctx: &MatchCtx) -> bool {
    terms.iter().all(|t| term_match(t, f, ctx) != t.neg)
}

pub fn body_needles(terms: &[Term]) -> Vec<String> {
    let mut v: Vec<String> = terms.iter().filter(|t| t.key == Some("body")).map(|t| t.value.to_lowercase()).collect();
    v.sort();
    v.dedup();
    v
}

/// What the word under the caret is, for the autocomplete: its byte range, its key (when typed) and the prefix.
pub struct Completion {
    pub start: usize,
    pub end: usize,
    pub key: Option<&'static str>,
    pub prefix: String,
}

pub fn completion_at(q: &str, caret: usize) -> Completion {
    let mut caret = caret.min(q.len());
    while !q.is_char_boundary(caret) {
        caret -= 1;
    }
    let start = q[..caret].rfind(char::is_whitespace).map(|i| i + q[i..].chars().next().map_or(1, char::len_utf8)).unwrap_or(0);
    let end = q[caret..].find(char::is_whitespace).map(|i| caret + i).unwrap_or(q.len());
    let word = q[start..caret].trim_start_matches(['-', '!']);
    match word.split_once(':').and_then(|(k, v)| canonical(k).map(|k| (k, v))) {
        Some((k, v)) => Completion { start, end, key: Some(k), prefix: v.to_string() },
        None => Completion { start, end, key: None, prefix: word.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::flow;

    fn hit(q: &str, f: &FlowSummary) -> bool {
        matches(&parse(q), f, &MatchCtx::default())
    }

    #[test]
    fn parses_operators_quotes_and_negation() {
        let t = parse(r#"-type:img size:>10kb body:"time out" foo"#);
        assert_eq!(t[0], Term { neg: true, key: Some("type"), op: Op::Colon, value: "img".into() });
        assert_eq!(t[1], Term { neg: false, key: Some("size"), op: Op::Gt, value: "10kb".into() });
        assert_eq!(t[2].value, "time out");
        assert_eq!(t[3].key, None);
        // an unfinished term filters nothing, and an unknown key is a plain word
        assert!(parse("host:").is_empty());
        assert_eq!(parse("http://x")[0].key, None);
    }

    #[test]
    fn terms_turn_back_into_text() {
        for q in [r#"-type:img size:>10kb body:"time out" foo"#, "host=a.com status:<=404 -x"] {
            let t = parse(q);
            let text = t.iter().map(Term::to_query).collect::<Vec<_>>().join(" ");
            assert_eq!(text, q);
            assert_eq!(parse(&text), t);
        }
    }

    #[test]
    fn status_classes_ranges_and_comparisons() {
        let f = flow("GET", "api.example.com", "/v1/users?id=2", Some(503));
        for q in ["status:5xx", "status:503", "status:500-599", "status:>=500", "s:404,503", "is:error"] {
            assert!(hit(q, &f), "{q}");
        }
        for q in ["status:4xx", "status:<500", "-status:5xx", "status:pending"] {
            assert!(!hit(q, &f), "{q}");
        }
    }

    #[test]
    fn hosts_paths_sizes_and_durations() {
        let mut f = flow("POST", "example.com", "/v1/users?id=2", Some(200));
        f.resp_size = 20 * 1024;
        f.duration_ms = Some(750.0);
        for q in ["host:*.example.com", "host:exam", "path:/v1/*", "method:put,post", "size:>10kb", "dur:>500ms", "dur:<1s", "users -host:other"] {
            assert!(hit(q, &f), "{q}");
        }
        for q in ["host=exam", "size:>1mb", "dur:>1s", "-users", "size:>junk"] {
            assert!(!hit(q, &f), "{q}");
        }
    }

    #[test]
    fn body_terms_use_the_background_hits() {
        let f = flow("GET", "a", "/", Some(200));
        let mut ctx = MatchCtx::default();
        let terms = parse("body:Timeout");
        assert!(!matches(&terms, &f, &ctx));
        assert_eq!(body_needles(&terms), vec!["timeout"]);
        ctx.body_hits.insert("timeout".into(), HashSet::from([f.id]));
        assert!(matches(&terms, &f, &ctx));
    }

    #[test]
    fn completion_finds_the_word_under_the_caret() {
        let c = completion_at("host:a -status:5 foo", 16);
        assert_eq!((c.key, c.prefix.as_str(), c.start, c.end), (Some("status"), "5", 7, 16));
        let c = completion_at("é ho", "é ho".len());
        assert_eq!((c.key, c.prefix.as_str(), c.start), (None, "ho", 3));
    }
}
