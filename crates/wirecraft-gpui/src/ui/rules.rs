//! Breakpoints, Map Local, Map Remote, Rewrite, Scripts, Block and Throttle.
//!
//! All kinds share one form. It edits a rule through its JSON names (`match/url`, `status`…), which are the same
//! names the settings file uses.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use wirecraft_core::rules::{Block, Breakpoint, MapLocal, MapRemote, Matcher, Rewrite};
use wirecraft_core::scripts::{self, LogLine, Script};
use wirecraft_core::store::Headers;
use wirecraft_core::{Flow, FlowSummary, Rules};

use super::widgets::{chip, empty, glyph, icon_button, info, label, mono, notify, sheet};
use super::{Workspace, pal};
use crate::assets::icon;
use crate::engine::Engine;
use crate::format;
use crate::theme::{MONO_FONT, Pal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Breakpoints,
    MapLocal,
    MapRemote,
    Rewrite,
    Scripts,
    Block,
    Throttle,
}

const KINDS: [Kind; 7] = [Kind::Breakpoints, Kind::MapLocal, Kind::MapRemote, Kind::Rewrite, Kind::Scripts, Kind::Block, Kind::Throttle];
const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"];
const TARGETS: [(&str, &str); 7] = [
    ("requestHeader", "Request header"),
    ("queryParam", "Query parameter"),
    ("url", "URL"),
    ("requestBody", "Request body"),
    ("responseHeader", "Response header"),
    ("status", "Status code"),
    ("responseBody", "Response body"),
];
const ACTIONS: [(&str, &str); 4] = [("set", "Set"), ("add", "Add"), ("remove", "Remove"), ("replace", "Find & replace")];
/// Name, added latency (ms), download and upload (kbit/s).
const PRESETS: [(&str, u64, u64, u64); 6] =
    [("3G", 300, 1600, 750), ("Slow 3G", 2000, 400, 400), ("4G", 80, 9000, 3000), ("DSL", 20, 2000, 1000), ("Edge", 840, 240, 200), ("Latency only", 500, 0, 0)];

impl Kind {
    /// The JSON name of its list of rules.
    fn key(self) -> &'static str {
        match self {
            Kind::Breakpoints => "breakpoints",
            Kind::MapLocal => "mapLocal",
            Kind::MapRemote => "mapRemote",
            Kind::Rewrite => "rewrite",
            Kind::Scripts => "scripts",
            Kind::Block => "block",
            Kind::Throttle => "throttle",
        }
    }

    fn title(self) -> (&'static str, &'static str) {
        match self {
            Kind::Breakpoints => ("octagon-pause", "Breakpoints"),
            Kind::MapLocal => ("map-pin", "Map local"),
            Kind::MapRemote => ("route", "Map remote"),
            Kind::Rewrite => ("wand-sparkles", "Rewrite"),
            Kind::Scripts => ("code-xml", "Scripts"),
            Kind::Block => ("shield-alert", "Block"),
            Kind::Throttle => ("timer", "Throttle"),
        }
    }

    fn help(self) -> &'static str {
        match self {
            Kind::Breakpoints => "Pause matching requests or responses so you can edit them before they continue.",
            Kind::MapLocal => "Answer matching requests with a response of your own. The server is never contacted.",
            Kind::MapRemote => "Send matching requests to a different server, such as production to localhost.",
            Kind::Rewrite => "Change headers, query parameters, URLs, bodies or status codes on the fly.",
            Kind::Scripts => "Run JavaScript on matching requests and responses to change them, or answer them yourself.",
            Kind::Block => "Refuse matching requests with 403 Forbidden.",
            Kind::Throttle => "Simulate a slow network with added latency and limited bandwidth.",
        }
    }

    /// The switch for the whole tool, where there is one.
    fn master(self) -> Option<String> {
        (!matches!(self, Kind::Block | Kind::Throttle)).then(|| format!("{}On", self.key()))
    }

    fn create(self) -> Value {
        let v = match self {
            Kind::Breakpoints => serde_json::to_value(Breakpoint::default()),
            Kind::MapLocal => serde_json::to_value(MapLocal { body: "{\n  \n}".into(), ..Default::default() }),
            Kind::MapRemote => serde_json::to_value(MapRemote { to: "http://localhost:3000".into(), ..Default::default() }),
            Kind::Rewrite => serde_json::to_value(Rewrite::default()),
            Kind::Scripts => serde_json::to_value(Script::default()),
            Kind::Block => serde_json::to_value(Block::default()),
            Kind::Throttle => Ok(Value::Null),
        };
        v.unwrap_or_default()
    }
}

pub fn matcher(host: &str) -> Matcher {
    Matcher { url: host.to_string(), methods: vec![] }
}

/// Host and path of a captured request, without its query.
fn endpoint(f: &FlowSummary, with_method: bool) -> Matcher {
    let default = if f.scheme == "https" { 443 } else { 80 };
    let port = if f.port == default { String::new() } else { format!(":{}", f.port) };
    let path = f.path.split('?').next().unwrap_or("");
    Matcher { url: format!("{}{port}{path}*", f.host), methods: if with_method { vec![f.method.clone()] } else { vec![] } }
}

/// Add a rule for a captured request and switch its tool on; returns the id of the rule.
pub fn add_from_flow(engine: &Engine, kind: Kind, f: &Flow) -> String {
    let s = &f.summary;
    let mut rule = kind.create();
    let m = match kind {
        Kind::MapRemote => matcher(&format!("{}*", s.host)),
        Kind::Rewrite | Kind::Scripts => endpoint(s, false),
        _ => endpoint(s, true),
    };
    rule["match"] = json!(m);
    if kind == Kind::MapLocal {
        let skip = ["content-length", "content-encoding", "transfer-encoding"];
        let headers: Headers = f.resp_headers.iter().filter(|(k, _)| !k.starts_with(':') && !skip.contains(&k.to_ascii_lowercase().as_str())).cloned().collect();
        if let Some(status) = s.status {
            rule["status"] = json!(status);
            rule["headers"] = json!(headers);
        }
        if let Ok(body) = String::from_utf8(wirecraft_core::proxy::decoded_body(&f.resp_body, &f.resp_headers).0.to_vec())
            && !body.is_empty()
        {
            rule["body"] = json!(body);
        }
    }
    let id = rule["id"].as_str().unwrap_or_default().to_string();
    edit(engine, |v| insert(v, kind, rule));
    id
}

fn insert(rules: &mut Value, kind: Kind, rule: Value) {
    if let Some(list) = rules[kind.key()].as_array_mut() {
        list.push(rule);
    }
    if let Some(m) = kind.master() {
        rules[m] = json!(true);
    }
}

fn edit(engine: &Engine, f: impl FnOnce(&mut Value)) {
    engine.edit_rules(|r| {
        let mut v = json!(r);
        f(&mut v);
        match serde_json::from_value::<Rules>(v) {
            Ok(new) => *r = new,
            Err(e) => tracing::error!("rule not changed: {e}"),
        }
    });
}

/// What a text field says, as the value stored in the rule. `None` while it makes no sense (yet).
fn parse(path: &str, text: &str) -> Option<Value> {
    let t = text.trim();
    Some(match path {
        "/status" => json!(t.parse::<u16>().ok().filter(|s| (100..=599).contains(s))?),
        "/timeoutMs" | "/latencyMs" | "/downloadKbps" | "/uploadKbps" => json!(if t.is_empty() { 0 } else { t.parse::<u64>().ok()? }),
        "/headers" => json!(format::text_to_headers(text)),
        "/hosts" => json!(t.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>()),
        _ => json!(text),
    })
}

fn show(path: &str, v: &Value) -> String {
    match (path, v) {
        ("/headers", v) => format::headers_to_text(&serde_json::from_value::<Headers>(v.clone()).unwrap_or_default()),
        ("/hosts", Value::Array(a)) => a.iter().filter_map(|h| h.as_str()).collect::<Vec<_>>().join(", "),
        ("/timeoutMs", v) if v == &json!(0) => String::new(),
        (_, Value::String(s)) => s.clone(),
        (_, Value::Null) => String::new(),
        (_, v) => v.to_string(),
    }
}

enum Field {
    Line(Entity<InputState>),
    Area(Entity<EditorState>),
}

pub struct RulesPanel {
    ws: Entity<Workspace>,
    engine: Arc<Engine>,
    kind: Kind,
    selected: Option<String>,
    fields: Vec<(&'static str, Field)>,
    /// Result of reading the script: what it defines, or why it can't run.
    check: Option<Result<String, String>>,
    checking: Option<Task<()>>,
    console: Vec<LogLine>,
    only_this: bool,
    lines: ScrollHandle,
}

impl RulesPanel {
    pub fn new(ws: Entity<Workspace>, engine: Arc<Engine>, kind: Kind, id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self { ws, engine, kind, selected: None, fields: vec![], check: None, checking: None, console: vec![], only_this: false, lines: ScrollHandle::new() };
        this.pick(id, window, cx);
        cx.spawn(async move |this, cx| {
            while this.update(cx, |this, cx| this.poll_console(cx)).is_ok() {
                cx.background_executor().timer(Duration::from_millis(500)).await;
            }
        })
        .detach();
        this
    }

    fn poll_console(&mut self, cx: &mut Context<Self>) {
        let fresh = scripts::logs(self.console.last().map_or(0, |l| l.seq));
        if self.kind == Kind::Scripts && !fresh.is_empty() {
            let at_end = self.lines.offset().y <= -self.lines.max_offset().y + px(8.);
            self.console.extend(fresh);
            let extra = self.console.len().saturating_sub(1000);
            self.console.drain(..extra);
            if at_end {
                self.lines.scroll_to_bottom();
            }
            cx.notify();
        }
    }

    fn all(&self) -> Value {
        json!(*self.engine.rules())
    }

    /// The object the form edits: the selected rule, or the throttle settings.
    fn current<'a>(&self, all: &'a mut Value) -> Option<&'a mut Value> {
        if self.kind == Kind::Throttle {
            return Some(&mut all["throttle"]);
        }
        let id = self.selected.as_deref()?;
        all[self.kind.key()].as_array_mut()?.iter_mut().find(|r| r["id"] == id)
    }

    fn change(&mut self, path: &str, to: Value, cx: &mut Context<Self>) {
        edit(&self.engine, |all| {
            if let Some(slot) = self.current(all).and_then(|r| r.pointer_mut(path)) {
                *slot = to;
            }
        });
        cx.notify();
    }

    fn open(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        self.pick(None, window, cx);
    }

    /// Select a rule (or the first one) and fill the form from it.
    fn pick(&mut self, id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let mut all = self.all();
        self.selected = id.or_else(|| all[self.kind.key()].get(0)?["id"].as_str().map(Into::into));
        self.fields.clear();
        self.check = None;
        cx.notify();
        let Some(rule) = self.current(&mut all).cloned() else { return };
        // (path, placeholder, several lines)
        let mut wanted: Vec<(&'static str, &'static str, bool)> = vec![];
        if self.kind != Kind::Throttle {
            wanted.push(("/match/url", "api.example.com/v1/*  (empty matches every request)", false));
        }
        if !matches!(self.kind, Kind::Throttle | Kind::Block) {
            wanted.push(("/name", "Name (optional)", false));
        }
        match self.kind {
            Kind::Breakpoints | Kind::Block => {}
            Kind::MapLocal => wanted.extend([("/status", "200", false), ("/file", "Use the body below", false), ("/headers", "", true), ("/body", "", true)]),
            Kind::MapRemote => wanted.push(("/to", "http://localhost:3000", false)),
            Kind::Rewrite => {
                let target = rule["target"].as_str().unwrap_or("");
                wanted.extend([("/key", if target == "queryParam" { "page" } else { "authorization" }, false), ("/find", "", false), ("/value", "", target.ends_with("Body"))]);
            }
            Kind::Scripts => wanted.extend([("/timeoutMs", "1000", false), ("/code", "", true)]),
            Kind::Throttle => wanted.extend([("/latencyMs", "0", false), ("/downloadKbps", "0", false), ("/uploadKbps", "0", false), ("/hosts", "Every host, or for example api.example.com, *.cdn.net", false)]),
        }
        for (path, hint, area) in wanted {
            let text = show(path, rule.pointer(path).unwrap_or(&Value::Null));
            let field = if area {
                let lang = match path {
                    "/code" => "javascript",
                    "/body" | "/value" if text.trim_start().starts_with(['{', '[']) => "json",
                    _ => "text",
                };
                let e = cx.new(|cx| EditorState::new(window, cx).language(lang).line_number(path == "/code").soft_wrap(path != "/code").default_value(text));
                cx.subscribe_in(&e, window, move |this, e, ev: &InputEvent, _, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let text = e.read(cx).value().to_string();
                        this.typed(path, &text, cx);
                    }
                })
                .detach();
                Field::Area(e)
            } else {
                let i = cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(text));
                cx.subscribe_in(&i, window, move |this, i, ev: &InputEvent, _, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let text = i.read(cx).value().to_string();
                        this.typed(path, &text, cx);
                    }
                })
                .detach();
                Field::Line(i)
            };
            self.fields.push((path, field));
        }
        if self.kind == Kind::Scripts {
            self.check_script(Duration::ZERO, cx);
        }
    }

    fn typed(&mut self, path: &'static str, text: &str, cx: &mut Context<Self>) {
        let Some(v) = parse(path, text) else { return };
        let mut all = self.all();
        if self.current(&mut all).and_then(|r| r.pointer(path).cloned()).as_ref() == Some(&v) {
            return;
        }
        self.change(path, v, cx);
        if self.kind == Kind::Throttle && path != "/hosts" {
            self.change("/preset", json!("Custom"), cx);
        }
        if path == "/code" {
            self.check_script(Duration::from_millis(400), cx);
        }
    }

    fn check_script(&mut self, wait: Duration, cx: &mut Context<Self>) {
        let mut all = self.all();
        let Some(code) = self.current(&mut all).and_then(|r| r["code"].as_str().map(String::from)) else { return };
        self.checking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let r = cx.background_spawn(async move { scripts::check(&code) }).await;
            let _ = this.update(cx, |this, cx| {
                this.check = Some(match r {
                    Ok(f) if f.is_empty() => Err("Defines neither onRequest nor onResponse, so it never runs".into()),
                    Ok(f) => Ok(format!("Defines {}", f.join(" and "))),
                    Err(e) => Err(e),
                });
                cx.notify();
            });
        }));
    }

    fn add(&mut self, rule: Value, window: &mut Window, cx: &mut Context<Self>) {
        let id = rule["id"].as_str().map(String::from);
        let kind = self.kind;
        edit(&self.engine, |all| insert(all, kind, rule));
        self.pick(id, window, cx);
    }

    fn duplicate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut all = self.all();
        if let Some(mut copy) = self.current(&mut all).cloned() {
            copy["id"] = self.kind.create()["id"].take();
            self.add(copy, window, cx);
        }
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.take() else { return };
        let key = self.kind.key();
        let at = self.all()[key].as_array().and_then(|l| l.iter().position(|r| r["id"] == id.as_str())).unwrap_or(0);
        edit(&self.engine, |all| {
            if let Some(list) = all[key].as_array_mut() {
                list.retain(|r| r["id"] != id.as_str());
            }
        });
        let all = self.all();
        let next = all[key].get(at).or_else(|| all[key].get(at.checked_sub(1)?)).and_then(|r| r["id"].as_str()).map(Into::into);
        self.pick(next, window, cx);
    }

    fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose".into()) });
        let id = self.selected.clone();
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                if this.kind == Kind::MapLocal && this.selected == id && let Some(p) = paths.first() {
                    this.change("/file", json!(p.display().to_string()), cx);
                    this.pick(id, window, cx);
                }
            });
        })
        .detach();
    }

    // ------------------------------------------------------------ drawing

    fn line(&self, path: &str) -> Option<AnyElement> {
        self.fields.iter().find(|f| f.0 == path).and_then(|(_, f)| match f {
            Field::Line(i) => Some(Input::new(i).text_size(px(12.)).when(path != "/name", |i| i.font_family(MONO_FONT)).into_any_element()),
            Field::Area(_) => None,
        })
    }

    fn area(&self, path: &str, height: f32, p: &Pal) -> Option<AnyElement> {
        self.fields.iter().find(|f| f.0 == path).and_then(|(_, f)| match f {
            Field::Area(e) => Some(
                div()
                    .h(px(height))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.sunken)
                    .overflow_hidden()
                    .child(Editor::new(e).appearance(false).bordered(false).h(relative(1.)).text_size(px(12.)))
                    .into_any_element(),
            ),
            Field::Line(_) => None,
        })
    }

    fn field(&self, name: impl Into<SharedString>, control: impl IntoElement, p: &Pal) -> Div {
        v_flex().gap(px(5.)).flex_1().min_w_0().child(label(name, p)).child(control)
    }

    fn tick(&self, path: &'static str, text: &'static str, rule: &Value, cx: &mut Context<Self>) -> Checkbox {
        let on = rule.pointer(path).and_then(Value::as_bool).unwrap_or(false);
        Checkbox::new(path).small().label(text).checked(on).on_click(cx.listener(move |this, on: &bool, _, cx| this.change(path, json!(on), cx)))
    }

    /// One of several values, as a row of buttons.
    fn choice(&self, path: &'static str, options: impl IntoIterator<Item = (&'static str, &'static str, bool)>, rule: &Value, p: &Pal, cx: &mut Context<Self>) -> Div {
        let now = rule.pointer(path).and_then(Value::as_str).unwrap_or("").to_string();
        h_flex().gap_1().flex_wrap().children(options.into_iter().map(|(v, name, enabled)| {
            chip(name, name, v == now, p).when(!enabled, |el| el.opacity(0.35)).on_click(cx.listener(move |this, _, window, cx| {
                if !enabled {
                    return;
                }
                this.change(path, json!(v), cx);
                if v == "url" || v == "status" {
                    let mut all = this.all();
                    let action = this.current(&mut all).map(|r| r["action"].clone()).unwrap_or_default();
                    if action == "add" || action == "remove" {
                        this.change("/action", json!("set"), cx);
                    }
                }
                this.pick(this.selected.clone(), window, cx);
            }))
        }))
    }

    fn render_match(&self, rule: &Value, p: &Pal, cx: &mut Context<Self>) -> Div {
        let methods: Vec<String> = serde_json::from_value(rule["match"]["methods"].clone()).unwrap_or_default();
        let any = chip("any-method", "Any", methods.is_empty(), p).on_click(cx.listener(|this, _, _, cx| this.change("/match/methods", json!([]), cx)));
        let buttons = METHODS.map(|m| {
            let on = methods.iter().any(|x| x == m);
            let mut next = methods.clone();
            if on { next.retain(|x| x != m) } else { next.push(m.into()) }
            chip(m, m, on, p).on_click(cx.listener(move |this, _, _, cx| this.change("/match/methods", json!(next), cx)))
        });
        v_flex()
            .gap_3()
            .child(
                self.field("Applies to", div().children(self.line("/match/url")), p)
                    .child(hint("Use * as a wildcard. Without a scheme it matches host/path?query, and a bare host matches every path on it.", p)),
            )
            .child(h_flex().gap_1().flex_wrap().child(any).children(buttons))
    }

    fn render_form(&self, rule: &Value, p: &Pal, cx: &mut Context<Self>) -> Div {
        let form = v_flex().gap_4();
        let text = |k: &str| rule[k].as_str().unwrap_or("").to_string();
        match self.kind {
            Kind::Breakpoints => form
                .child(self.field("Pause on", h_flex().gap_4().child(self.tick("/request", "Request, before it is sent", rule, cx)).child(self.tick("/response", "Response, before the client gets it", rule, cx)), p))
                .child(hint("Paused exchanges open in the inspector, where you continue or abort them. Clients may give up if you leave them waiting.", p)),
            Kind::MapLocal => form
                .child(
                    h_flex()
                        .items_end()
                        .gap_3()
                        .child(self.field("Status", div().children(self.line("/status")), p).flex_none().w(px(90.)))
                        .child(self.field("Body from a file (optional)", div().children(self.line("/file")), p))
                        .child(Button::new("choose").outline().small().icon(icon("folder-open")).label("Choose…").on_click(cx.listener(|this, _, window, cx| this.choose_file(window, cx)))),
                )
                .child(self.field("Headers, one per line", div().children(self.area("/headers", 90., p)), p))
                .when(text("file").trim().is_empty(), |el| el.child(self.field("Body", div().children(self.area("/body", 190., p)), p))),
            Kind::MapRemote => {
                let to = text("to");
                let end = if rule["replacePath"] == true { "?x=1" } else { "/v1/users?x=1" };
                form.child(self.field("Send to", div().children(self.line("/to")), p))
                    .child(self.tick("/replacePath", "Replace the path instead of adding to it", rule, cx))
                    .child(
                        v_flex()
                            .gap_1()
                            .p_3()
                            .rounded(px(6.))
                            .bg(p.sunken)
                            .font_family(MONO_FONT)
                            .text_size(px(11.5))
                            .child(div().text_color(p.text3).child("https://api.example.com/v1/users?x=1"))
                            .child(h_flex().gap_2().text_color(p.text).child(glyph("arrow-right", 12., p.accent_text)).child(format!("{}{end}", to.trim().trim_end_matches('/')))),
                    )
            }
            Kind::Rewrite => {
                let (target, action) = (text("target"), text("action"));
                let whole = target == "url" || target == "status";
                let named = matches!(target.as_str(), "requestHeader" | "responseHeader" | "queryParam");
                let value = match (action.as_str(), target.as_str()) {
                    ("replace", _) if rule["regex"] == true => "Replace with ($1 is the first group)",
                    ("replace", _) => "Replace with",
                    (_, "status") => "Status code",
                    _ => "Value",
                };
                form.child(self.field("Change", self.choice("/target", TARGETS.map(|(v, n)| (v, n, true)), rule, p, cx), p))
                    .child(self.field("Action", self.choice("/action", ACTIONS.map(|(v, n)| (v, n, !(whole && (v == "add" || v == "remove")))), rule, p, cx), p))
                    .when(named, |el| {
                        let name = if target == "queryParam" { "Parameter name" } else { "Header name" };
                        el.child(self.field(if action == "replace" { format!("{name} (empty for all)") } else { name.into() }, div().children(self.line("/key")), p))
                    })
                    .when(action == "replace", |el| {
                        let broken = (rule["regex"] == true).then(|| regex::Regex::new(&text("find")).err()).flatten();
                        el.child(self.field("Find", div().children(self.line("/find")), p))
                            .when_some(broken, |el, _| el.child(div().text_size(px(11.5)).text_color(p.bad).child("This regular expression isn't valid, so the rule changes nothing.")))
                            .child(self.tick("/regex", "Regular expression", rule, cx))
                    })
                    .when(action != "remove", |el| el.child(self.field(value, div().children(self.line("/value")).children(self.area("/value", 170., p)), p)))
                    .when(target.starts_with("response") || target == "status", |el| el.child(hint("Response rules wait for the whole response (up to 32 MB) and remove its compression.", p)))
            }
            Kind::Scripts => {
                let id = text("id");
                let check = self.check.as_ref().map(|c| {
                    let (name, color, text) = match c {
                        Ok(t) => ("circle-check", p.ok, t),
                        Err(t) => ("circle-alert", p.bad, t),
                    };
                    h_flex().flex_1().min_w_0().gap_1().text_size(px(11.5)).text_color(color).child(glyph(name, 12., color)).child(div().min_w_0().truncate().child(text.clone()))
                });
                form.child(
                    h_flex()
                        .gap_4()
                        .child(self.tick("/request", "Run onRequest", rule, cx))
                        .child(self.tick("/response", "Run onResponse", rule, cx))
                        .child(div().flex_1())
                        .child(label("Time limit, ms", p))
                        .child(div().w(px(80.)).children(self.line("/timeoutMs"))),
                )
                .child(
                    v_flex()
                        .gap(px(5.))
                        .child(h_flex().gap_3().child(label("Code", p)).child(div().flex_1().min_w_0().children(check)).child(
                            Button::new("reset-state").ghost().xsmall().label("Reset state").tooltip("Forget what this script kept in context.state").on_click(move |_, window, cx| {
                                scripts::reset_state(Some(&id));
                                notify(info, "Script state cleared", "context.state starts empty on the next run.", window, cx);
                            }),
                        ))
                        .children(self.area("/code", 280., p)),
                )
                .child(self.render_console(&text("name"), p, cx))
                .child(hint("Scripts run in a sandbox without network, files or timers, in up to 64 MB of memory. One that fails or takes too long leaves the exchange unchanged and is marked in the table.", p))
            }
            Kind::Block => form.child(hint("Matching requests get 403 Forbidden from WireCraft and never reach the server.", p)),
            Kind::Throttle => {
                let preset = text("preset");
                form.child(self.field(
                    "Preset",
                    h_flex().gap_1().flex_wrap().children(PRESETS.map(|(name, latency, down, up)| {
                        chip(name, name, name == preset, p).on_click(cx.listener(move |this, _, window, cx| {
                            for (k, v) in [("/latencyMs", json!(latency)), ("/downloadKbps", json!(down)), ("/uploadKbps", json!(up)), ("/preset", json!(name)), ("/enabled", json!(true))] {
                                this.change(k, v, cx);
                            }
                            this.pick(None, window, cx);
                        }))
                    })),
                    p,
                ))
                .child(
                    h_flex()
                        .gap_3()
                        .child(self.field("Latency, ms", div().children(self.line("/latencyMs")), p))
                        .child(self.field("Download, kbit/s", div().children(self.line("/downloadKbps")), p))
                        .child(self.field("Upload, kbit/s", div().children(self.line("/uploadKbps")), p)),
                )
                .child(hint("0 means no limit. Latency is added before each request is sent on.", p))
                .child(self.field("Only these hosts, separated by commas", div().children(self.line("/hosts")), p))
            }
        }
    }

    fn render_console(&self, name: &str, p: &Pal, cx: &mut Context<Self>) -> Div {
        let own = if name.trim().is_empty() { "Script".to_string() } else { format!("Script · {}", name.trim()) };
        let lines: Vec<_> = self.console.iter().filter(|l| !self.only_this || l.script == own).collect();
        let none = lines.is_empty();
        let rows = lines.into_iter().map(|l| {
            let color = match l.level.as_str() {
                "error" => p.bad,
                "warn" => p.warn,
                _ => p.text,
            };
            let flow = l.flow_id;
            h_flex()
                .id(("log", l.seq as usize))
                .items_start()
                .gap_2()
                .px_3()
                .py(px(1.))
                .child(div().flex_none().text_color(p.text3).child(format::clock(l.at)))
                .when_some(flow, |el, id| {
                    el.cursor_pointer().hover(|s| s.bg(p.hover)).child(div().flex_none().text_color(p.accent_text).child(format!("#{id}"))).on_click(cx.listener(move |this, _, window, cx| {
                        this.ws.clone().update(cx, |ws, cx| {
                            ws.close_overlay(window, cx);
                            ws.select(id, window, cx);
                        })
                    }))
                })
                .child(div().flex_1().min_w_0().text_color(color).child(l.message.clone()))
        });
        v_flex()
            .rounded(px(6.))
            .border_1()
            .border_color(p.border)
            .overflow_hidden()
            .child(
                h_flex()
                    .h(px(28.))
                    .px_3()
                    .gap_3()
                    .bg(p.raised)
                    .border_b_1()
                    .border_color(p.line)
                    .child(label("Console", p))
                    .child(div().flex_1())
                    .child(Checkbox::new("only-this").xsmall().label("This script only").checked(self.only_this).on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.only_this = *on;
                        cx.notify();
                    })))
                    .child(icon_button("clear-console", "trash", "Clear").xsmall().on_click(cx.listener(|this, _, _, cx| {
                        scripts::clear_logs();
                        this.console.clear();
                        cx.notify();
                    }))),
            )
            .child(
                mono().id("console").h(px(110.)).py_1().text_size(px(11.)).overflow_y_scroll().track_scroll(&self.lines).children(rows).when(none, |el| {
                    el.child(div().px_3().text_color(p.text3).child("What scripts write with console.log appears here."))
                }),
            )
    }

    fn render_list(&self, all: &Value, p: &Pal, cx: &mut Context<Self>) -> AnyElement {
        let on = self.kind.master().is_none_or(|m| all[m] == true);
        let rules = all[self.kind.key()].as_array().cloned().unwrap_or_default();
        let rows = rules.iter().enumerate().map(|(i, r)| {
            let id = r["id"].as_str().unwrap_or_default().to_string();
            let active = self.selected.as_deref() == Some(&id);
            let m: Matcher = serde_json::from_value(r["match"].clone()).unwrap_or_default();
            let url = if m.url.is_empty() { "Any URL".to_string() } else { m.url };
            let what = if m.methods.is_empty() { url } else { format!("{} {url}", m.methods.join(",")) };
            let name = r["name"].as_str().unwrap_or("").trim().to_string();
            let enabled = r["enabled"] == true;
            let (key, toggle) = (self.kind.key(), id.clone());
            h_flex()
                .id(("rule", i))
                .role(Role::ListItem)
                .aria_label(what.clone())
                .aria_selected(active)
                .mx_2()
                .px_2()
                .py(px(6.))
                .gap_2()
                .rounded(px(6.))
                .cursor_pointer()
                .when(active, |el| el.bg(p.selected))
                .when(!active, |el| el.hover(|s| s.bg(p.hover)))
                .child(Checkbox::new(("rule-on", i)).small().checked(enabled).on_click(cx.listener(move |this, on: &bool, _, cx| {
                    edit(&this.engine, |all| {
                        if let Some(r) = all[key].as_array_mut().and_then(|l| l.iter_mut().find(|r| r["id"] == toggle.as_str())) {
                            r["enabled"] = json!(on);
                        }
                    });
                    cx.notify();
                })))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .when(!(enabled && on), |el| el.opacity(0.55))
                        .when(!name.is_empty(), |el| el.child(div().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(name)))
                        .child(mono().truncate().text_size(px(11.)).text_color(p.text2).child(what)),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.pick(Some(id.clone()), window, cx)))
        });
        v_flex()
            .w(px(270.))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(p.border)
            .child(div().flex_1().min_h_0().child(div().id("rule-list").size_full().py_2().child(v_flex().gap(px(2.)).children(rows)).overflow_y_scrollbar()))
            .child(div().p_2().border_t_1().border_color(p.line).child(
                Button::new("add-rule").outline().w_full().icon(icon("plus")).label("Add rule").on_click(cx.listener(|this, _, window, cx| {
                    let mut rule = this.kind.create();
                    // an empty pattern would apply to every request from this moment on
                    rule["match"] = json!(matcher("api.example.com/*"));
                    this.add(rule, window, cx)
                })),
            ))
            .into_any_element()
    }
}

fn hint(text: impl Into<SharedString>, p: &Pal) -> Div {
    div().text_size(px(11.5)).text_color(p.text3).child(text.into())
}

impl Render for RulesPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let mut all = self.all();
        let count = |k: Kind| match k {
            Kind::Throttle => (all["throttle"]["enabled"] == true) as usize,
            _ if k.master().is_some_and(|m| all[m] != true) => 0,
            _ => all[k.key()].as_array().map_or(0, |l| l.iter().filter(|r| r["enabled"] == true).count()),
        };
        let me = cx.entity();
        let strip = super::widgets::tabs(
            "rule-kinds",
            KINDS.map(|k| (k, SharedString::from(k.title().1), Some(count(k)).filter(|n| *n > 0))),
            self.kind,
            &p,
            move |k, window, cx| me.update(cx, |this, cx| this.open(k, window, cx)),
        );
        let (path, on) = match self.kind.master() {
            Some(m) => (m.clone(), all[m] == true),
            None => ("throttle/enabled".to_string(), all["throttle"]["enabled"] == true),
        };
        let switch = (self.kind != Kind::Block).then(|| {
            Switch::new("master").small().label(if on { "On" } else { "Off" }).checked(on).on_click(cx.listener(move |this, on: &bool, _, cx| {
                edit(&this.engine, |all| {
                    if let Some(s) = all.pointer_mut(&format!("/{path}")) {
                        *s = json!(on);
                    }
                });
                cx.notify();
            }))
        });
        let list = (self.kind != Kind::Throttle).then(|| self.render_list(&all, &p, cx));
        let (name, title) = self.kind.title();
        let form = match self.current(&mut all) {
            Some(rule) => {
                let rule = rule.clone();
                let head = (self.kind != Kind::Throttle).then(|| {
                    v_flex()
                        .gap_4()
                        .child(
                            h_flex()
                                .gap_2()
                                .child(div().flex_1().children(self.line("/name")))
                                .child(Button::new("duplicate").ghost().small().icon(icon("copy")).label("Duplicate").on_click(cx.listener(|this, _, window, cx| this.duplicate(window, cx))))
                                .child(Button::new("delete").ghost().small().icon(icon("trash")).label("Delete").on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))),
                        )
                        .child(self.render_match(&rule, &p, cx))
                        .child(div().h(px(1.)).bg(p.line))
                });
                let form = self.render_form(&rule, &p, cx);
                div().id("rule-form").size_full().child(v_flex().p_4().gap_4().children(head).child(form)).overflow_y_scrollbar().into_any_element()
            }
            None => empty(name, format!("No {}{} yet", title.to_lowercase(), if title.ends_with('s') { "" } else { " rules" }), "Add one here, or right-click a request in the table to start from it.", &p).into_any_element(),
        };
        let content = v_flex()
            .size_full()
            .child(h_flex().h(px(36.)).flex_none().px_3().border_b_1().border_color(p.line).child(strip))
            .child(h_flex().h(px(40.)).flex_none().px_4().gap_3().bg(p.raised).border_b_1().border_color(p.line).child(div().flex_1().text_size(px(12.)).text_color(p.text2).child(self.kind.help())).children(switch))
            .child(h_flex().flex_1().min_h_0().items_stretch().children(list).child(div().flex_1().min_w_0().h_full().child(form)));
        let ws = self.ws.clone();
        sheet("rules", "list-filter", "Rules", size(px(1000.), px(700.)), div(), content, move |_, window, cx| ws.update(cx, |w, cx| w.close_overlay(window, cx)), cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the one of GPUI would hide it
    use core::prelude::v1::test;

    #[test]
    fn every_field_round_trips_through_the_rule() {
        for (path, text) in [
            ("/status", "404"),
            ("/headers", "a: 1\nb: x: y"),
            ("/hosts", "a.com, *.b.net"),
            ("/timeoutMs", "250"),
            ("/timeoutMs", ""),
            ("/body", " keep\nspace "),
        ] {
            assert_eq!(show(path, &parse(path, text).unwrap()), text, "{path}");
        }
        assert_eq!(parse("/status", "99"), None);
        assert_eq!(parse("/latencyMs", "fast"), None);
    }

    #[test]
    fn a_new_rule_fits_into_the_rules_and_turns_its_tool_on() {
        for k in KINDS.into_iter().filter(|k| *k != Kind::Throttle) {
            let mut all = json!(Rules::default());
            insert(&mut all, k, k.create());
            let back: Rules = serde_json::from_value(all).unwrap();
            let all = json!(back);
            assert_eq!(all[k.key()].as_array().unwrap().len(), 1, "{k:?}");
            assert!(k.master().is_none_or(|m| all[m] == true), "{k:?}");
        }
    }

    #[test]
    fn an_endpoint_leaves_out_the_query_and_the_usual_port() {
        let mut f = crate::format::tests::flow("POST", "a.com", "/x?y=1", Some(200));
        f.scheme = "https".into();
        f.port = 443;
        assert_eq!(endpoint(&f, true).url, "a.com/x*");
        assert_eq!(endpoint(&f, true).methods, ["POST"]);
        f.port = 8443;
        assert_eq!(endpoint(&f, false).url, "a.com:8443/x*");
    }
}
