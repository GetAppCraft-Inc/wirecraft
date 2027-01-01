//! The captured flows as the table and the sidebar show them: filtered, sorted, grouped and counted.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use wirecraft_core::{FlowSummary, StoreEvent};

use crate::format::{base_domain, is_error};
use crate::query::{self, MatchCtx, Term};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    All,
    Xhr,
    Js,
    Css,
    Img,
    Media,
    Ws,
    Grpc,
    Gql,
    Errors,
}

pub const CHIPS: [(Chip, &str); 10] = [
    (Chip::All, "All"),
    (Chip::Xhr, "XHR"),
    (Chip::Js, "JS"),
    (Chip::Css, "CSS"),
    (Chip::Img, "Img"),
    (Chip::Media, "Media"),
    (Chip::Ws, "WS"),
    (Chip::Grpc, "gRPC"),
    (Chip::Gql, "GraphQL"),
    (Chip::Errors, "Errors"),
];

impl Chip {
    fn matches(self, f: &FlowSummary) -> bool {
        match self {
            Chip::All => true,
            Chip::Xhr => f.xhr || f.kind == "JSON" || f.kind == "GQL",
            Chip::Js => f.kind == "JS",
            Chip::Css => f.kind == "CSS",
            Chip::Img => f.kind == "Img",
            Chip::Media => f.kind == "Media",
            Chip::Ws => f.kind == "WS",
            Chip::Grpc => f.kind == "gRPC",
            Chip::Gql => f.kind == "GQL",
            Chip::Errors => is_error(f) || f.status.is_some_and(|s| s >= 400),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    App,
    Domain,
    Device,
}

/// What the sidebar narrows the table to.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Pinned,
    Host(String),
    /// A group, and optionally one entry in it.
    Group(Grouping, String, Option<String>),
}

pub fn device(f: &FlowSummary) -> String {
    let addr = f.client_addr.as_str();
    let ip = addr.parse::<std::net::SocketAddr>().map(|a| a.ip()).or_else(|_| addr.parse());
    match ip {
        _ if addr == "wirecraft" => "WireCraft".into(),
        Ok(ip) if ip.to_canonical().is_loopback() => "This computer".into(),
        Ok(ip) => ip.to_canonical().to_string(),
        Err(_) => addr.to_string(),
    }
}

/// The group a flow belongs to, and its entry in that group.
fn group_of(g: Grouping, f: &FlowSummary) -> (String, String) {
    let client = || f.client.clone().unwrap_or_else(|| "Unknown".into());
    match g {
        Grouping::App => (client(), f.host.clone()),
        Grouping::Domain => (base_domain(&f.host), f.host.clone()),
        Grouping::Device => (device(f), client()),
    }
}

impl Source {
    fn matches(&self, f: &FlowSummary, ctx: &MatchCtx) -> bool {
        match self {
            Source::Pinned => ctx.pinned.contains(&f.id),
            Source::Host(h) => f.host == *h,
            Source::Group(g, outer, inner) => {
                let (o, i) = group_of(*g, f);
                o == *outer && inner.as_ref().is_none_or(|x| *x == i)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Col {
    Id,
    Tls,
    Method,
    Status,
    Host,
    Path,
    Type,
    Size,
    Duration,
    Time,
    Client,
}

#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub key: String,
    pub count: usize,
    /// Every request to it was encrypted.
    pub tls: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Group {
    pub key: String,
    pub count: usize,
    pub children: Vec<Entry>,
}

pub struct Flows {
    rows: Vec<FlowSummary>,
    index: HashMap<u64, usize>,
    /// Ids in table order.
    pub visible: Vec<u64>,
    shown: HashSet<u64>,
    pub sort: (Col, bool),
    pub chip: Chip,
    pub source: Option<Source>,
    terms: Vec<Term>,
    pub ctx: MatchCtx,
    /// The table stands still while traffic keeps arriving.
    pub paused: bool,
    /// Matching requests that arrived while the table stood still.
    pub held: usize,
    stale: bool,
    last_refilter: (Instant, Duration),
    /// Counts need another pass.
    pub uncounted: bool,
}

impl Default for Flows {
    fn default() -> Self {
        Self {
            rows: vec![],
            index: HashMap::new(),
            visible: vec![],
            shown: HashSet::new(),
            sort: (Col::Id, false),
            chip: Chip::All,
            source: None,
            terms: vec![],
            ctx: MatchCtx::default(),
            paused: false,
            held: 0,
            stale: false,
            last_refilter: (Instant::now(), Duration::ZERO),
            uncounted: true,
        }
    }
}

impl Flows {
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn get(&self, id: u64) -> Option<&FlowSummary> {
        self.index.get(&id).map(|&i| &self.rows[i])
    }

    pub fn iter(&self) -> impl Iterator<Item = &FlowSummary> {
        self.rows.iter()
    }

    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    pub fn filtered(&self) -> bool {
        !self.terms.is_empty() || self.chip != Chip::All || self.source.is_some()
    }

    fn matches(&self, f: &FlowSummary) -> bool {
        self.chip.matches(f) && self.source.as_ref().is_none_or(|s| s.matches(f, &self.ctx)) && query::matches(&self.terms, f, &self.ctx)
    }

    pub fn set_query(&mut self, q: &str) {
        self.terms = query::parse(q);
        self.refilter();
    }

    pub fn reset(&mut self, all: Vec<FlowSummary>) {
        self.rows = all;
        self.reindex();
        self.refilter();
    }

    fn reindex(&mut self) {
        self.index = self.rows.iter().enumerate().map(|(i, f)| (f.id, i)).collect();
        self.uncounted = true;
    }

    /// Work out again which rows are visible, and in which order.
    pub fn refilter(&mut self) {
        let t = Instant::now();
        let mut v: Vec<&FlowSummary> = self.rows.iter().filter(|f| self.matches(f)).collect();
        let (col, desc) = self.sort;
        v.sort_by(|a, b| {
            let o = match col {
                Col::Id | Col::Tls => a.id.cmp(&b.id),
                Col::Method => a.method.cmp(&b.method),
                Col::Status => a.status.cmp(&b.status),
                Col::Host => a.host.cmp(&b.host),
                Col::Path => a.path.cmp(&b.path),
                Col::Type => a.kind.cmp(&b.kind),
                Col::Size => a.resp_size.cmp(&b.resp_size),
                Col::Duration => a.duration_ms.unwrap_or(-1.0).total_cmp(&b.duration_ms.unwrap_or(-1.0)),
                Col::Time => a.started.total_cmp(&b.started),
                Col::Client => a.client.cmp(&b.client),
            }
            .then(a.id.cmp(&b.id));
            if desc { o.reverse() } else { o }
        });
        self.visible = v.iter().map(|f| f.id).collect();
        self.shown = self.visible.iter().copied().collect();
        self.held = 0;
        self.stale = false;
        self.last_refilter = (Instant::now(), t.elapsed());
    }

    /// Take in what the store reported. Cheap for new rows in arrival order; anything that could move or hide
    /// existing rows waits for [`Self::settle`].
    pub fn apply(&mut self, events: Vec<StoreEvent>) {
        for ev in events {
            self.uncounted = true;
            match ev {
                StoreEvent::Upsert { flow } => {
                    let hit = self.matches(&flow);
                    if let Some(&i) = self.index.get(&flow.id) {
                        self.stale |= hit != self.shown.contains(&flow.id) || (hit && self.sort.0 != Col::Id);
                        self.rows[i] = *flow;
                        continue;
                    }
                    self.index.insert(flow.id, self.rows.len());
                    if hit && self.paused {
                        self.held += 1;
                    } else if hit {
                        self.stale |= self.sort != (Col::Id, false);
                        self.visible.push(flow.id);
                        self.shown.insert(flow.id);
                    }
                    self.rows.push(*flow);
                }
                StoreEvent::Removed { ids } => {
                    let gone: HashSet<u64> = ids.into_iter().collect();
                    self.rows.retain(|f| !gone.contains(&f.id));
                    self.visible.retain(|id| !gone.contains(id));
                    self.shown.retain(|id| !gone.contains(id));
                    self.ctx.pinned.retain(|id| !gone.contains(id));
                    self.reindex();
                }
                StoreEvent::Cleared => {
                    self.ctx.pinned.clear();
                    self.ctx.body_hits.clear();
                    self.reset(vec![]);
                }
            }
        }
    }

    /// Refilter if needed, but spend no more than about a tenth of the time on it.
    pub fn settle(&mut self) -> bool {
        let (at, cost) = self.last_refilter;
        if !self.stale || self.paused || at.elapsed() < cost * 10 {
            return false;
        }
        self.refilter();
        true
    }

    pub fn position(&self, id: u64) -> Option<usize> {
        if self.sort == (Col::Id, false) && let Ok(i) = self.visible.binary_search(&id) {
            return Some(i);
        }
        self.visible.iter().position(|v| *v == id)
    }

    pub fn chip_counts(&self) -> [usize; CHIPS.len()] {
        let mut n = [0; CHIPS.len()];
        for f in &self.rows {
            for (i, (c, _)) in CHIPS.iter().enumerate() {
                n[i] += c.matches(f) as usize;
            }
        }
        n
    }

    /// Busiest groups first, narrowed to those containing `find`.
    pub fn groups(&self, g: Grouping, find: &str) -> Vec<Group> {
        let mut map: HashMap<String, HashMap<String, (usize, bool)>> = HashMap::new();
        for f in &self.rows {
            let (outer, inner) = group_of(g, f);
            let e = map.entry(outer).or_default().entry(inner).or_insert((0, true));
            e.0 += 1;
            e.1 &= f.tls;
        }
        let find = find.trim().to_lowercase();
        let has = |s: &str| s.to_lowercase().contains(&find);
        let mut out: Vec<Group> = map
            .into_iter()
            .filter_map(|(key, m)| {
                let count = m.values().map(|v| v.0).sum();
                let whole = has(&key);
                let mut children: Vec<Entry> =
                    m.into_iter().filter(|(k, _)| whole || has(k)).map(|(key, (count, tls))| Entry { key, count, tls }).collect();
                children.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key)));
                (whole || !children.is_empty()).then_some(Group { key, count, children })
            })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::flow;

    fn up(id: u64, host: &str, status: Option<u16>) -> StoreEvent {
        let mut f = flow("GET", host, "/", status);
        f.id = id;
        f.client_addr = "127.0.0.1:5000".into();
        f.client = Some(if id.is_multiple_of(2) { "curl" } else { "chrome" }.into());
        StoreEvent::Upsert { flow: Box::new(f) }
    }

    #[test]
    fn rows_enter_and_leave_as_they_change() {
        let mut m = Flows::default();
        m.set_query("status:5xx");
        m.apply(vec![up(1, "a.com", None), up(2, "b.com", Some(500))]);
        assert_eq!(m.visible, [2]);
        m.apply(vec![up(1, "a.com", Some(503))]);
        m.last_refilter.1 = Duration::ZERO;
        assert!(m.settle());
        assert_eq!(m.visible, [1, 2]);
        assert!(!m.settle());
        m.apply(vec![StoreEvent::Removed { ids: vec![1] }]);
        assert_eq!((m.visible.as_slice(), m.len(), m.get(2).is_some(), m.get(1).is_none()), ([2].as_slice(), 1, true, true));
        m.apply(vec![StoreEvent::Cleared, up(3, "c", Some(501))]);
        assert_eq!(m.visible, [3]);
    }

    #[test]
    fn a_paused_table_holds_new_rows() {
        let mut m = Flows::default();
        m.apply(vec![up(1, "a.com", Some(200))]);
        m.paused = true;
        m.apply(vec![up(2, "a.com", Some(200)), up(3, "a.com", Some(200))]);
        assert_eq!((m.visible.len(), m.held), (1, 2));
        m.paused = false;
        m.refilter();
        assert_eq!((m.visible.len(), m.held), (3, 0));
    }

    #[test]
    fn sorting_and_sources() {
        let mut m = Flows::default();
        m.apply(vec![up(1, "b.x.com", Some(404)), up(2, "a.x.com", Some(200)), up(3, "c.org", Some(200))]);
        m.sort = (Col::Host, true);
        m.refilter();
        assert_eq!(m.visible, [3, 1, 2]);
        assert_eq!(m.position(1), Some(1));
        let g = m.groups(Grouping::Domain, "");
        assert_eq!((g[0].key.as_str(), g[0].count, g[0].children.len()), ("x.com", 2, 2));
        assert_eq!(m.groups(Grouping::App, "a.x")[0].key, "curl");
        assert_eq!(m.groups(Grouping::Device, "")[0].key, "This computer");
        m.source = Some(Source::Group(Grouping::Domain, "x.com".into(), Some("a.x.com".into())));
        m.refilter();
        assert_eq!(m.visible, [2]);
        m.source = None;
        m.chip = Chip::Errors;
        m.refilter();
        assert_eq!((m.visible.as_slice(), m.chip_counts()[9]), ([1].as_slice(), 1));
    }
}
