//! Everything about the selected request.

use std::ops::Range;
use std::sync::Arc;

use base64::Engine as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wirecraft_core::store::Headers;
use wirecraft_core::{Flow, FlowState, MessageDescriptor};

use super::compose::PausedForm;
use super::table::row_menu;
use super::widgets::{dot, empty, glyph, icon_button, key_values, mono, pill, tabs};
use super::*;
use crate::theme::{MONO_FONT, Pal};

/// Longer bodies are shown clipped; saving and exporting always use all of it.
const DISPLAY_CAP: usize = 2 << 20;
/// Above this, colouring costs more than it helps.
const HIGHLIGHT_CAP: usize = 400 << 10;
const HEX_CAP: usize = 64 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Headers,
    Query,
    Cookies,
    Body,
    Messages,
    Auth,
    Timing,
    Tls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Pretty,
    Raw,
    Hex,
}

/// A body prepared for display.
#[derive(Default)]
struct Body {
    size: usize,
    decoded: usize,
    /// Formatted JSON, or a readable form of protobuf.
    pretty: Option<String>,
    raw: Option<String>,
    hex: String,
    language: &'static str,
    image: Option<Arc<Image>>,
    notes: Vec<String>,
}

impl Body {
    fn modes(&self) -> Vec<Mode> {
        [(Mode::Pretty, self.pretty.is_some() || self.image.is_some()), (Mode::Raw, self.raw.is_some()), (Mode::Hex, true)].into_iter().filter(|m| m.1).map(|m| m.0).collect()
    }

    /// The wanted mode, or the nearest one this body has.
    fn mode(&self, wanted: Mode) -> Mode {
        let m = self.modes();
        if m.contains(&wanted) { wanted } else { m[0] }
    }
}

struct Detail {
    flow: Flow,
    request: Body,
    response: Body,
}

fn language(content_type: &str) -> &'static str {
    let ct = content_type.to_ascii_lowercase();
    [("json", "json"), ("javascript", "javascript"), ("ecmascript", "javascript"), ("html", "html"), ("xml", "html"), ("svg", "html"), ("css", "css")]
        .into_iter()
        .find(|(k, _)| ct.contains(k))
        .map_or("text", |l| l.1)
}

fn image_format(content_type: &str) -> Option<ImageFormat> {
    Some(match content_type.split(';').next()?.trim().to_ascii_lowercase().as_str() {
        "image/png" => ImageFormat::Png,
        "image/jpeg" | "image/jpg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::Webp,
        "image/gif" => ImageFormat::Gif,
        "image/svg+xml" => ImageFormat::Svg,
        "image/bmp" => ImageFormat::Bmp,
        "image/tiff" => ImageFormat::Tiff,
        "image/x-icon" | "image/vnd.microsoft.icon" => ImageFormat::Ico,
        _ => return None,
    })
}

fn hex_dump(b: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(b.len() * 5);
    for (i, row) in b.chunks(16).enumerate() {
        let _ = write!(s, "{:08x}  ", i * 16);
        for j in 0..16 {
            let _ = match row.get(j) {
                Some(b) => write!(s, "{b:02x} "),
                None => write!(s, "   "),
            };
            if j == 7 {
                s.push(' ');
            }
        }
        s.push(' ');
        s.extend(row.iter().map(|b| if (0x20..0x7f).contains(b) { *b as char } else { '.' }));
        s.push('\n');
    }
    s
}

/// `schema` is the message this is known to be.
fn prepare(raw: &[u8], headers: &Headers, truncated: bool, schema: Option<&MessageDescriptor>) -> Body {
    let (decoded, error) = wirecraft_core::proxy::decoded_body(raw, headers);
    let ct = format::header(headers, "content-type").unwrap_or("");
    let mut notes: Vec<String> = error.into_iter().collect();
    if truncated {
        notes.push("Capture stopped: the body is larger than WireCraft keeps".into());
    }
    let clipped = &decoded[..decoded.len().min(DISPLAY_CAP)];
    let text = match std::str::from_utf8(clipped) {
        Ok(s) => Some(s),
        // cut in the middle of a character
        Err(e) if e.error_len().is_none() && clipped.len() < decoded.len() => std::str::from_utf8(&clipped[..e.valid_up_to()]).ok(),
        Err(_) => None,
    };
    if clipped.len() < decoded.len() {
        notes.push(format!("Showing the first {} of {}", format::bytes(DISPLAY_CAP as u64), format::bytes(decoded.len() as u64)));
    }
    let grpc = wirecraft_core::grpc::decode_body_as(&decoded, ct, format::header(headers, "grpc-encoding"), schema).map(|v| crate::proto::text(&v));
    let json = || {
        let t = text?.trim_start();
        t.starts_with(['{', '[']).then(|| serde_json::from_slice::<serde_json::Value>(&decoded).ok()).flatten().and_then(|v| serde_json::to_string_pretty(&v).ok())
    };
    let pretty = grpc.or_else(json).filter(|p| p.len() <= DISPLAY_CAP);
    let image = image_format(ct).filter(|_| !decoded.is_empty()).map(|f| Arc::new(Image::from_bytes(f, decoded.to_vec())));
    Body {
        size: raw.len(),
        decoded: decoded.len(),
        language: if pretty.is_some() { "json" } else { language(ct) },
        pretty,
        raw: text.map(Into::into),
        hex: hex_dump(&decoded[..decoded.len().min(HEX_CAP)]),
        image,
        notes,
    }
}

pub struct Inspector {
    detail: Option<Detail>,
    request_tab: Tab,
    response_tab: Tab,
    request_mode: Mode,
    response_mode: Mode,
    request_editor: Entity<EditorState>,
    response_editor: Entity<EditorState>,
    /// What each editor shows, so that a flow that is still loading doesn't lose its scroll position.
    shown: [Option<(u64, Mode, usize)>; 2],
    messages: UniformListScrollHandle,
    message: Option<usize>,
    paused: Option<(u64, &'static str, Entity<PausedForm>)>,
}

impl Inspector {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let mut editor = || cx.new(|cx| EditorState::new(window, cx).language("text").line_number(true).searchable(true).soft_wrap(true));
        Self {
            detail: None,
            request_tab: Tab::Headers,
            response_tab: Tab::Body,
            request_mode: Mode::Pretty,
            response_mode: Mode::Pretty,
            request_editor: editor(),
            response_editor: editor(),
            shown: [None; 2],
            messages: UniformListScrollHandle::new(),
            message: None,
            paused: None,
        }
    }
}

impl Workspace {
    /// Read the selected flow again. Decoding and formatting happen in the background.
    pub(super) fn load_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_paused(window, cx);
        let Some(id) = self.selected else {
            self.inspector.detail = None;
            return;
        };
        let read = move |e: &Engine| {
            let flow = e.store.get(id)?;
            let schemas = e.schemas();
            let (sent, received) = schemas.call(&flow.summary.path).unzip();
            let named = |h: &Headers| schemas.named(format::header(h, "content-type")?);
            Some(Detail {
                request: prepare(&flow.req_body, &flow.req_headers, flow.req_body_truncated, sent.or_else(|| named(&flow.req_headers)).as_ref()),
                response: prepare(&flow.resp_body, &flow.resp_headers, flow.resp_body_truncated, received.or_else(|| named(&flow.resp_headers)).as_ref()),
                flow,
            })
        };
        job(&self.engine.clone(), window, cx, read, move |this, d, window, cx| {
            if this.selected != Some(id) {
                return;
            }
            let other = this.inspector.detail.as_ref().is_none_or(|d| d.flow.summary.id != id);
            let socket = d.as_ref().is_some_and(|d| d.flow.summary.kind == "WS" || !d.flow.ws.is_empty());
            let tab = &mut this.inspector.response_tab;
            match *tab {
                Tab::Body if socket => *tab = Tab::Messages,
                Tab::Messages if !socket => *tab = Tab::Body,
                _ => {}
            }
            if other {
                this.inspector.message = None;
            }
            this.inspector.detail = d;
            this.sync_editors(window, cx);
            cx.notify();
        });
    }

    fn sync_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let i = &mut self.inspector;
        let Some(d) = &i.detail else { return };
        for (n, (body, editor, mode)) in [(&d.request, &i.request_editor, i.request_mode), (&d.response, &i.response_editor, i.response_mode)].into_iter().enumerate() {
            let mode = body.mode(mode);
            let text = match mode {
                Mode::Pretty => body.pretty.as_deref().unwrap_or(""),
                Mode::Raw => body.raw.as_deref().unwrap_or(""),
                Mode::Hex => &body.hex,
            };
            let key = Some((d.flow.summary.id, mode, text.len()));
            if i.shown[n] == key {
                continue;
            }
            i.shown[n] = key;
            let lang = if mode == Mode::Hex || text.len() > HIGHLIGHT_CAP { "text" } else { body.language };
            editor.update(cx, |e, cx| {
                e.set_highlighter(lang, cx);
                e.set_value(text.to_string(), window, cx);
            });
        }
    }

    /// Open the editor for a request held at a breakpoint, or drop it once the request moved on.
    pub(super) fn sync_paused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.selected.and_then(|id| self.paused.iter().find(|p| p.flow_id == id)).cloned();
        let open = self.inspector.paused.as_ref().map(|(id, phase, _)| (*id, *phase));
        if held.as_ref().map(|p| (p.flow_id, p.phase)) == open {
            return;
        }
        self.inspector.paused = held.map(|p| {
            let (id, phase, ws) = (p.flow_id, p.phase, cx.entity());
            (id, phase, cx.new(|cx| PausedForm::new(ws, p, window, cx)))
        });
        cx.notify();
    }

    pub(super) fn render_inspector(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let Some(f) = self.selected.and_then(|id| self.flows.get(id)).cloned() else {
            return div().size_full().bg(p.panel).child(empty("eye", "No request selected", "Select a row to see its headers, body and timing.", &p)).into_any_element();
        };
        let id = f.id;
        let url = format::full_url(&f);
        let copied = url.clone();
        let tunnel = f.method == "CONNECT";
        let pinned = self.flows.ctx.pinned.contains(&id);
        let detail = self.inspector.detail.as_ref().filter(|d| d.flow.summary.id == id);
        let (color, soft, text) = match (f.state, f.status) {
            (FlowState::Paused, _) => (p.warn, p.warn_soft, "Paused at a breakpoint".to_string()),
            (_, Some(s)) => {
                let reason = detail.and_then(|d| d.flow.status_text.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| format::status_text(s).into());
                (p.status(Some(s)), p.sunken, format!("{s} {reason}"))
            }
            (FlowState::Error, _) => (p.bad, p.bad_soft, "Failed".into()),
            (FlowState::Tunnel, _) => (p.warn, p.warn_soft, "Tunnelled, not decrypted".into()),
            _ => (p.info, p.info_soft, "Waiting for a response".into()),
        };
        let ws = cx.entity();
        let fact = |name: &str, text: String| h_flex().gap(px(4.)).flex_none().text_size(px(11.)).text_color(p.text2).font_family(MONO_FONT).child(glyph(name, 11., p.text3)).child(text);
        let protocol = detail.and_then(|d| d.flow.tls.as_ref()).and_then(|t| t.version.as_ref().map(|v| (v, &t.alpn))).map_or_else(
            || f.http_version.clone(),
            |(v, alpn)| format!("{}{}", v.replace("TLSv", "TLS ").replace('_', "."), alpn.as_ref().map(|a| format!(" · {a}")).unwrap_or_default()),
        );
        let head = v_flex()
            .flex_none()
            .p_3()
            .gap_2()
            .border_b_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .gap_2()
                    .child(pill(f.method.clone(), p.method(&f.method), p.sunken).font_family(MONO_FONT))
                    .child(mono().id("url").flex_1().min_w_0().truncate().text_size(px(12.)).child(url.clone()).tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(url.clone()).build(window, cx)))
                    .child(
                        h_flex()
                            .flex_none()
                            .child(icon_button("i-url", "copy", "Copy URL").on_click(cx.listener(move |t, _, w, cx| t.copy(copied.clone(), "Copied URL", w, cx))))
                            .child(icon_button("i-pin", "pin", if pinned { "Unpin" } else { "Pin" }).selected(pinned).on_click(cx.listener(move |t, _, _, cx| t.toggle_pin(id, cx))))
                            .when(!tunnel, |el| {
                                el.child(icon_button("i-repeat", "repeat", "Repeat").on_click(cx.listener(move |t, _, w, cx| t.replay(id, w, cx))))
                                    .child(icon_button("i-edit", "pencil", "Edit and repeat").on_click(cx.listener(move |t, _, w, cx| t.open_compose(Some(id), w, cx))))
                                    .child(icon_button("i-curl", "square-terminal", "Copy as cURL").on_click(cx.listener(move |t, _, w, cx| t.copy_as(id, copyas::Format::Curl, w, cx))))
                            })
                            .child(icon_button("i-more", "ellipsis", "More").dropdown_menu_with_anchor(Anchor::TopRight, move |m, w, cx| row_menu(m, ws.clone(), id, w, cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .overflow_hidden()
                    .child(h_flex().h(px(20.)).px_2().gap(px(6.)).flex_none().rounded(px(5.)).bg(soft).text_color(color).text_size(px(11.5)).font_weight(FontWeight::SEMIBOLD).child(dot(6., color)).child(text))
                    .child(fact("clock", if f.state == FlowState::Live { "live".into() } else { format::duration(f.duration_ms) }))
                    .child(fact("arrow-up-from-line", format::bytes(f.req_size)))
                    .child(fact("arrow-down-to-line", format::bytes(f.resp_size)))
                    .child(fact(if f.tls { "lock" } else { "lock-open" }, protocol)),
            )
            .when(!f.applied.is_empty(), |el| {
                el.child(h_flex().gap_1().flex_wrap().children(f.applied.iter().map(|a| pill(a.clone(), p.accent_text, p.accent_soft))).when_some(f.note.clone(), |el, n| {
                    el.child(mono().min_w_0().truncate().text_size(px(11.)).text_color(p.text2).child(n))
                }))
            })
            .when_some(f.error.clone(), |el, e| {
                el.child(h_flex().items_start().gap_2().p_2().rounded(px(6.)).bg(p.bad_soft).text_color(p.bad).text_size(px(12.)).child(glyph("circle-alert", 13., p.bad)).child(div().flex_1().min_w_0().child(e)))
            });

        let body = if let Some((_, _, form)) = &self.inspector.paused {
            form.clone().into_any_element()
        } else {
            let below = self.saved.inspector_below || self.cramped;
            let request = self.render_side(false, &p, cx);
            let response = self.render_side(true, &p, cx);
            let split = if below { h_resizable("sides-h") } else { v_resizable("sides-v") };
            split
                .child(resizable_panel().size(px(if below { self.room / 2. } else { 250. })).size_range(px(90.)..px(3000.)).child(request))
                .child(resizable_panel().size_range(px(90.)..px(3000.)).child(response))
                .into_any_element()
        };
        v_flex().size_full().bg(p.panel).child(head).child(div().flex_1().min_h_0().child(body)).into_any_element()
    }

    fn render_side(&self, response: bool, p: &Pal, cx: &mut Context<Self>) -> AnyElement {
        let i = &self.inspector;
        let active = if response { i.response_tab } else { i.request_tab };
        let id = self.selected;
        let Some(d) = i.detail.as_ref().filter(|d| Some(d.flow.summary.id) == id) else { return div().into_any_element() };
        let f = &d.flow;
        let headers = if response { &f.resp_headers } else { &f.req_headers };
        let cookies = format::cookies(headers, response);
        let query = if response { vec![] } else { format::query_params(&f.summary.path) };
        let items: Vec<(Tab, SharedString, Option<usize>)> = if response {
            let middle = if f.summary.kind == "WS" || !f.ws.is_empty() { (Tab::Messages, "Messages".into(), Some(f.ws.len())) } else { (Tab::Body, "Body".into(), None) };
            vec![middle, (Tab::Headers, "Headers".into(), Some(headers.len())), (Tab::Cookies, "Cookies".into(), Some(cookies.len())), (Tab::Timing, "Timing".into(), None), (Tab::Tls, "TLS".into(), None)]
        } else {
            vec![
                (Tab::Headers, "Headers".into(), Some(headers.len())),
                (Tab::Query, "Query".into(), Some(query.len())),
                (Tab::Cookies, "Cookies".into(), Some(cookies.len())),
                (Tab::Body, "Body".into(), None),
                (Tab::Auth, "Auth".into(), None),
            ]
        };
        let ws = cx.entity();
        let strip = tabs(if response { "response-tabs" } else { "request-tabs" }, items, active, p, move |t, _, cx| {
            ws.update(cx, |this, cx| {
                *if response { &mut this.inspector.response_tab } else { &mut this.inspector.request_tab } = t;
                cx.notify();
            })
        });
        let pairs = |rows: &[(String, String)], id: &'static str| scroll(id, key_values(id, rows.iter().map(|(k, v)| (k.as_str(), v.as_str())), p));
        let none = |t: &str| div().p_3().text_size(px(12.)).text_color(p.text3).child(t.to_string()).into_any_element();
        let content = match active {
            Tab::Headers if response && !f.resp_trailers.is_empty() => {
                let all: Vec<_> = headers.iter().cloned().chain(f.resp_trailers.iter().map(|(k, v)| (format!("{k} (trailer)"), v.clone()))).collect();
                pairs(&all, "response-headers")
            }
            Tab::Headers => pairs(headers, if response { "response-headers" } else { "request-headers" }),
            Tab::Query => pairs(&query, "query"),
            Tab::Cookies => pairs(&cookies, if response { "response-cookies" } else { "request-cookies" }),
            Tab::Auth => match auth(headers) {
                Some(rows) => pairs(&rows, "auth"),
                None => none("No Authorization header"),
            },
            Tab::Timing => scroll("timing", timing(f, p)),
            Tab::Tls => match &f.tls {
                Some(t) => {
                    let text = |v: &Option<String>| v.clone().unwrap_or_else(|| "—".into());
                    let rows = [
                        ("Protocol", text(&t.version)),
                        ("Cipher", text(&t.cipher)),
                        ("ALPN", text(&t.alpn)),
                        ("Server name", text(&t.sni)),
                        ("Decrypted", if f.summary.state == FlowState::Tunnel { "No, tunnelled untouched" } else { "Yes, with WireCraft's certificate" }.into()),
                    ]
                    .map(|(k, v)| (k.to_string(), v));
                    pairs(&rows, "tls")
                }
                None => none("Plain HTTP: no TLS on this connection."),
            },
            Tab::Messages => self.render_messages(f, p, cx),
            Tab::Body if f.summary.state == FlowState::Tunnel => none("Tunnelled connections aren't decrypted, so there is no body to show."),
            Tab::Body => self.render_body(response, d, p, cx),
        };
        let copy = (active == Tab::Headers).then(|| {
            let text = format::headers_to_text(headers);
            icon_button(if response { "copy-response" } else { "copy-request" }, "copy", "Copy all headers").xsmall().on_click(cx.listener(move |this, _, window, cx| this.copy(text.clone(), "Copied headers", window, cx)))
        });
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .h(px(32.))
                    .flex_none()
                    .px_2()
                    .gap_2()
                    .bg(p.raised)
                    .border_b_1()
                    .border_color(p.line)
                    .child(strip.flex_1().min_w_0().overflow_hidden())
                    .children(copy)
                    .child(div().flex_none().text_size(px(9.5)).font_weight(FontWeight::SEMIBOLD).text_color(p.text3).child(if response { "RESPONSE" } else { "REQUEST" })),
            )
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }

    fn render_body(&self, response: bool, d: &Detail, p: &Pal, cx: &mut Context<Self>) -> AnyElement {
        let i = &self.inspector;
        let (body, editor, wanted) = if response { (&d.response, &i.response_editor, i.response_mode) } else { (&d.request, &i.request_editor, i.request_mode) };
        if body.size == 0 {
            let waiting = response && d.flow.summary.state == FlowState::Pending;
            return div().p_3().text_size(px(12.)).text_color(p.text3).child(if waiting { "Waiting for the response…" } else { "No body" }).into_any_element();
        }
        let mode = body.mode(wanted);
        let id = d.flow.summary.id;
        let size = if body.size == body.decoded { format::bytes(body.size as u64) } else { format!("{} · {} decoded", format::bytes(body.size as u64), format::bytes(body.decoded as u64)) };
        let side = if response { "response" } else { "request" };
        let modes = body.modes().into_iter().map(|m| {
            let name = match m {
                Mode::Pretty if body.image.is_some() && body.pretty.is_none() => "Preview",
                Mode::Pretty => "Pretty",
                Mode::Raw => "Raw",
                Mode::Hex => "Hex",
            };
            Button::new(SharedString::from(format!("{side}-{name}"))).ghost().xsmall().label(name).selected(m == mode).on_click(cx.listener(move |this, _, window, cx| {
                *if response { &mut this.inspector.response_mode } else { &mut this.inspector.request_mode } = m;
                this.sync_editors(window, cx);
                cx.notify();
            }))
        });
        let text = if mode == Mode::Pretty { body.pretty.clone() } else { body.raw.clone() };
        let bar = h_flex()
            .h(px(28.))
            .flex_none()
            .px_2()
            .gap_1()
            .children(modes)
            .child(div().flex_1())
            .child(mono().text_size(px(10.5)).text_color(p.text3).child(size))
            .when_some(text, |el, t| {
                el.child(
                    icon_button(SharedString::from(format!("{side}-copy")), "copy", "Copy body").xsmall().on_click(cx.listener(move |this, _, window, cx| this.copy(t.clone(), "Copied body", window, cx))),
                )
            })
            .child(icon_button(SharedString::from(format!("{side}-save")), "download", "Save body as…").xsmall().on_click(cx.listener(move |this, _, window, cx| this.save_body(id, response, window, cx))));
        let view = match &body.image {
            Some(image) if mode == Mode::Pretty && body.pretty.is_none() => {
                div().size_full().p_4().flex().items_center().justify_center().bg(p.sunken).child(img(image.clone()).max_w_full().max_h_full().object_fit(ObjectFit::ScaleDown)).into_any_element()
            }
            _ => Editor::new(editor).readonly(true).appearance(false).bordered(false).h(relative(1.)).text_size(px(12.)).into_any_element(),
        };
        v_flex()
            .size_full()
            .bg(p.sunken)
            .child(bar.bg(p.panel).border_b_1().border_color(p.line))
            .children(body.notes.iter().map(|n| h_flex().flex_none().gap_2().px_3().py_1().bg(p.warn_soft).text_color(p.warn).text_size(px(11.5)).child(glyph("triangle-alert", 12., p.warn)).child(n.clone())))
            .child(div().flex_1().min_h_0().child(view))
            .into_any_element()
    }

    fn render_messages(&self, f: &Flow, p: &Pal, cx: &mut Context<Self>) -> AnyElement {
        if f.ws.is_empty() {
            return div().p_3().text_size(px(12.)).text_color(p.text3).child("No messages yet").into_any_element();
        }
        let p = *p;
        let list = uniform_list(
            "messages",
            f.ws.len(),
            cx.processor(move |this, range: Range<usize>, _, cx| {
                let Some(d) = &this.inspector.detail else { return vec![] };
                let ws = &d.flow.ws;
                range
                    .filter(|i| *i < ws.len())
                    .map(|i| {
                        let m = &ws[i];
                        let (name, color) = if m.outgoing { ("arrow-up", p.info) } else { ("arrow-down", p.ok) };
                        h_flex()
                            .id(("message", i))
                            .h(px(24.))
                            .px_3()
                            .gap_2()
                            .cursor_pointer()
                            .border_b_1()
                            .border_color(p.line)
                            .font_family(MONO_FONT)
                            .text_size(px(11.))
                            .when(this.inspector.message == Some(i), |el| el.bg(p.selected))
                            .hover(|s| s.bg(p.hover))
                            .child(glyph(name, 12., color))
                            .child(div().w(px(60.)).flex_none().text_color(p.text3).child(format::clock(m.at)))
                            .child(div().w(px(50.)).flex_none().text_color(p.text3).child(m.kind))
                            .child(div().flex_1().min_w_0().truncate().child(m.data.chars().take(300).collect::<String>().replace('\n', " ")))
                            .child(div().flex_none().text_color(p.text3).child(format::bytes(m.len)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.inspector.message = if this.inspector.message == Some(i) { None } else { Some(i) };
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect()
            }),
        )
        .size_full()
        .track_scroll(&self.inspector.messages);
        let open = self.inspector.message.and_then(|i| f.ws.get(i)).map(|m| {
            let text = crate::diff::normalise(&m.data);
            let copy = text.clone();
            v_flex()
                .h(px(180.))
                .flex_none()
                .border_t_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .h(px(28.))
                        .px_3()
                        .gap_2()
                        .text_size(px(11.))
                        .text_color(p.text2)
                        .child(format!("{} · {}{}", if m.outgoing { "Sent" } else { "Received" }, format::bytes(m.len), if m.truncated { " · shown in part" } else { "" }))
                        .child(div().flex_1())
                        .child(icon_button("copy-message", "copy", "Copy message").xsmall().on_click(cx.listener(move |this, _, window, cx| this.copy(copy.clone(), "Copied message", window, cx)))),
                )
                .child(div().flex_1().min_h_0().child(scroll("message-text", mono().px_3().pb_2().text_size(px(11.5)).child(text).into_any_element())))
        });
        v_flex()
            .size_full()
            .child(div().flex_1().min_h_0().relative().child(list).vertical_scrollbar(&self.inspector.messages))
            .children(open)
            .into_any_element()
    }
}

fn scroll(id: &'static str, content: AnyElement) -> AnyElement {
    div().id(id).size_full().child(content).overflow_y_scrollbar().into_any_element()
}

/// The Authorization header taken apart: the user of a Basic login, the claims of a JWT.
fn auth(h: &Headers) -> Option<Vec<(String, String)>> {
    let v = format::header(h, "authorization").or_else(|| format::header(h, "proxy-authorization"))?;
    let (scheme, cred) = v.split_once(' ').unwrap_or((v, ""));
    let mut rows = vec![("Scheme".to_string(), scheme.to_string())];
    let b64 = base64::engine::general_purpose::STANDARD;
    if scheme.eq_ignore_ascii_case("basic")
        && let Some((user, pass)) = b64.decode(cred.trim()).ok().and_then(|d| String::from_utf8(d).ok()).and_then(|s| s.split_once(':').map(|(a, b)| (a.to_string(), b.to_string())))
    {
        rows.push(("User name".into(), user));
        rows.push(("Password".into(), pass));
        return Some(rows);
    }
    let url64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let parts: Vec<&str> = cred.split('.').collect();
    if parts.len() == 3 {
        for (name, part) in [("JWT header", parts[0]), ("JWT payload", parts[1])] {
            let json = url64.decode(part.trim_end_matches('=')).ok().and_then(|d| serde_json::from_slice::<serde_json::Value>(&d).ok());
            if let Some(v) = json {
                rows.push((name.into(), serde_json::to_string_pretty(&v).unwrap_or_default()));
            }
        }
    }
    rows.push(("Credentials".into(), cred.to_string()));
    Some(rows)
}

fn timing(f: &Flow, p: &Pal) -> AnyElement {
    let t = &f.timing;
    let parts = [("Request", t.request_ms, p.info), ("Waiting", t.waiting_ms, p.warn), ("Download", t.download_ms, p.ok)];
    let total = t.total_ms.or(f.summary.duration_ms).unwrap_or_else(|| parts.iter().filter_map(|x| x.1).sum()).max(0.001);
    let mut before = 0.;
    let bars = parts.map(|(name, ms, color)| {
        let (start, len) = (before / total, ms.unwrap_or(0.) / total);
        before += ms.unwrap_or(0.);
        h_flex()
            .gap_3()
            .text_size(px(12.))
            .child(div().w(px(70.)).flex_none().text_color(p.text2).child(name))
            .child(
                div().flex_1().h(px(8.)).relative().rounded(px(4.)).bg(p.sunken).when(ms.is_some(), |el| {
                    el.child(div().absolute().h_full().rounded(px(4.)).bg(color).left(relative(start.min(0.99) as f32)).w(relative(len.clamp(0.008, 1.) as f32)))
                }),
            )
            .child(mono().w(px(70.)).flex_none().text_right().child(format::duration(ms)))
    });
    let rows = [
        ("Total".to_string(), format::duration(t.total_ms.or(f.summary.duration_ms))),
        ("Started".into(), format::timestamp(t.started)),
        ("Client".into(), format!("{} · {}", f.summary.client.as_deref().unwrap_or("unknown"), f.summary.client_addr)),
        ("Protocol".into(), f.resp_http_version.clone().unwrap_or_else(|| f.summary.http_version.clone())),
    ];
    v_flex()
        .child(v_flex().p_3().gap_2().children(bars))
        .child(key_values("timing-rows", rows.iter().map(|(k, v)| (k.as_str(), v.as_str())), p))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    // the one of GPUI would hide it
    use core::prelude::v1::test;

    fn h(ct: &str) -> Headers {
        vec![("Content-Type".into(), ct.into())]
    }

    #[test]
    fn bodies_choose_a_sensible_view() {
        let b = prepare(br#"{"a":[1]}"#, &h("application/json"), false, None);
        assert_eq!((b.mode(Mode::Pretty), b.language, b.pretty.as_deref()), (Mode::Pretty, "json", Some("{\n  \"a\": [\n    1\n  ]\n}")));
        let b = prepare(b"<p>hi</p>", &h("text/html; charset=utf-8"), false, None);
        assert_eq!((b.mode(Mode::Pretty), b.language), (Mode::Raw, "html"));
        let b = prepare(&[0xff, 0, 1], &h("application/octet-stream"), true, None);
        assert_eq!((b.modes(), b.notes.len()), (vec![Mode::Hex], 1));
        // a short row keeps its text in the same column as a full one
        let (full, short) = (hex_dump(b"0123456789abcdef"), b.hex.trim_end());
        assert!(short.starts_with("00000000  ff 00 01 ") && short.ends_with(" ..."));
        assert_eq!(short.find("..."), full.find("0123456789abcdef"));
        assert!(prepare(b"\x89PNG", &h("image/png"), false, None).image.is_some());
    }

    #[test]
    fn a_clipped_character_keeps_the_text() {
        let s = "é".repeat(DISPLAY_CAP / 2 + 10);
        let b = prepare(format!("x{s}").as_bytes(), &h("text/plain"), false, None);
        assert_eq!(b.raw.unwrap().len(), DISPLAY_CAP - 1);
        assert_eq!(b.notes.len(), 1);
    }

    #[test]
    fn credentials_are_taken_apart() {
        let a = |v: &str| auth(&vec![("authorization".into(), v.into())]).unwrap();
        assert_eq!(a("Basic dXNlcjpwYTpzcw==")[1..], [("User name".into(), "user".into()), ("Password".into(), "pa:ss".into())]);
        let jwt = a("Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig");
        assert!(jwt[2].1.contains("\"sub\": \"1\""));
        assert!(auth(&vec![]).is_none());
    }
}
