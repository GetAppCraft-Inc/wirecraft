//! Writing a request by hand, and changing one that is held at a breakpoint.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wirecraft_core::{Flow, Paused, Resume};

use super::widgets::{bad, glyph, label, notify, sheet};
use super::*;
use crate::assets::icon;
use crate::theme::MONO_FONT;

const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// The parts of a message that both forms edit.
struct Fields {
    headers: Entity<TextareaState>,
    body: Entity<EditorState>,
}

impl Fields {
    fn new(headers: String, body: String, window: &mut Window, cx: &mut App) -> Self {
        let json = body.trim_start().starts_with(['{', '[']);
        Self {
            headers: cx.new(|cx| TextareaState::new(window, cx).placeholder("name: value").default_value(headers)),
            body: cx.new(|cx| EditorState::new(window, cx).language(if json { "json" } else { "text" }).line_number(true).soft_wrap(true).default_value(body)),
        }
    }

    /// Ctrl+Enter (Cmd+Enter on macOS) in either field.
    fn on_submit<V: 'static>(&self, window: &mut Window, cx: &mut Context<V>, run: fn(&mut V, &mut Window, &mut Context<V>)) {
        cx.subscribe_in(&self.headers, window, move |v, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { secondary: true, .. }) {
                run(v, window, cx);
            }
        })
        .detach();
        cx.subscribe_in(&self.body, window, move |v, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { secondary: true, .. }) {
                run(v, window, cx);
            }
        })
        .detach();
    }

    fn render(&self, p: &crate::theme::Pal) -> Div {
        let frame = || div().flex_1().min_h_0().rounded(px(6.)).border_1().border_color(p.border).overflow_hidden().bg(p.sunken);
        v_flex()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(label("Headers, one per line", p))
            .child(frame().child(Textarea::new(&self.headers).appearance(false).bordered(false).h(relative(1.)).font_family(MONO_FONT).text_size(px(12.))))
            .child(label("Body", p))
            .child(frame().flex_grow_2().child(Editor::new(&self.body).appearance(false).bordered(false).h(relative(1.)).text_size(px(12.))))
    }
}

trait Grow {
    fn flex_grow_2(self) -> Self;
}
impl Grow for Div {
    fn flex_grow_2(mut self) -> Self {
        self.style().flex_grow = Some(2.);
        self
    }
}

pub struct Compose {
    ws: Entity<Workspace>,
    method: SharedString,
    url: Entity<InputState>,
    fields: Fields,
}

impl Compose {
    pub fn new(ws: Entity<Workspace>, from: Option<Flow>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (method, url, headers, body) = match &from {
            Some(f) => {
                // the length is worked out again when the request is sent
                let h: Vec<_> = f.req_headers.iter().filter(|(k, _)| !k.starts_with(':') && !k.eq_ignore_ascii_case("content-length")).cloned().collect();
                let body = String::from_utf8(f.req_body.to_vec()).unwrap_or_default();
                (f.summary.method.clone(), format::full_url(&f.summary), format::headers_to_text(&h), body)
            }
            None => ("GET".into(), "https://".into(), "accept: */*".into(), String::new()),
        };
        let url = cx.new(|cx| InputState::new(window, cx).placeholder("https://…").default_value(url));
        url.update(cx, |u, cx| {
            let end = u.value().len();
            u.set_selected_range(end..end, cx);
            u.focus(window, cx)
        });
        cx.subscribe_in(&url, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.send(window, cx);
            }
        })
        .detach();
        let fields = Fields::new(headers, body, window, cx);
        fields.on_submit(window, cx, Self::send);
        Self { ws, method: method.into(), url, fields }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().trim().to_string();
        let headers = format::text_to_headers(&self.fields.headers.read(cx).value());
        let body = self.fields.body.read(cx).value().to_string();
        let method = self.method.clone();
        // after this update: closing the panel ends it
        let ws = self.ws.clone();
        window.defer(cx, move |window, cx| {
            ws.update(cx, |ws, cx| match ws.engine.send(&method, &url, &headers, body) {
                Ok(id) => {
                    ws.close_overlay(window, cx);
                    ws.reveal_new(id, window, cx);
                }
                Err(e) => notify(bad, "Couldn't send the request", e, window, cx),
            });
        });
    }
}

impl Render for Compose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let this = cx.entity();
        let method = Button::new("method").outline().label(self.method.clone()).dropdown_caret(true).dropdown_menu(move |mut m, _, _| {
            for name in METHODS {
                let this = this.clone();
                m = m.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                    this.update(cx, |this, cx| {
                        this.method = name.into();
                        cx.notify();
                    })
                }));
            }
            m
        });
        let body = v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(method)
                    .child(Input::new(&self.url).font_family(MONO_FONT))
                    .child(Button::new("send").primary().icon(icon("send")).label("Send").on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))),
            )
            .child(self.fields.render(&p))
            .child(div().text_size(px(11.5)).text_color(p.text3).child("The request goes through the proxy, so your rules and breakpoints apply to it."));
        let ws = self.ws.clone();
        sheet("compose", "send", "Compose a request", size(px(780.), px(620.)), div(), body, move |_, window, cx| ws.update(cx, |w, cx| w.close_overlay(window, cx)), cx)
    }
}

/// Replaces the inspector while the selected request is held.
pub struct PausedForm {
    ws: Entity<Workspace>,
    held: Paused,
    /// The URL of a request, the status of a response.
    line: Entity<InputState>,
    fields: Fields,
}

impl PausedForm {
    pub fn new(ws: Entity<Workspace>, held: Paused, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line = held.status.map_or_else(|| held.url.clone(), |s| s.to_string());
        let body = if held.binary { String::new() } else { held.body.clone() };
        let fields = Fields::new(format::headers_to_text(&held.headers), body, window, cx);
        fields.on_submit(window, cx, |this, window, cx| this.resume(false, window, cx));
        Self {
            ws,
            line: cx.new(|cx| InputState::new(window, cx).default_value(line)),
            fields,
            held,
        }
    }

    /// Only what was changed is sent along, so that an untouched message goes on exactly as it came.
    fn edits(&self, cx: &App) -> R<Resume> {
        let line = self.line.read(cx).value().trim().to_string();
        let headers = format::text_to_headers(&self.fields.headers.read(cx).value());
        let body = self.fields.body.read(cx).value().to_string();
        let mut r = Resume::default();
        match self.held.status {
            Some(old) => {
                let new = line.parse::<u16>().ok().filter(|s| (100..1000).contains(s)).ok_or("The status must be a number from 100 to 999")?;
                r.status = (new != old).then_some(new);
            }
            None => r.url = (line != self.held.url).then_some(line),
        }
        r.headers = (format::headers_to_text(&headers) != format::headers_to_text(&self.held.headers)).then_some(headers);
        r.body = (if self.held.binary { !body.is_empty() } else { body != self.held.body }).then_some(body);
        Ok(r)
    }

    fn resume(&mut self, abort: bool, window: &mut Window, cx: &mut Context<Self>) {
        let r = if abort { Ok(Resume { abort, ..Default::default() }) } else { self.edits(cx) };
        let r = match r {
            Ok(r) => r,
            Err(e) => return notify(bad, "Not sent", e, window, cx),
        };
        let (ws, id) = (self.ws.clone(), self.held.flow_id);
        window.defer(cx, move |window, cx| {
            ws.update(cx, |ws, cx| {
                if !ws.engine.breaks.resume(id, r) {
                    notify(widgets::info, "That exchange is gone", "The client disconnected while it was held.", window, cx);
                }
                ws.paused = ws.engine.breaks.list();
                ws.sync_paused(window, cx);
                cx.notify();
            });
        });
    }
}

impl Render for PausedForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let response = self.held.status.is_some();
        v_flex()
            .size_full()
            .p_3()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .p_2()
                    .rounded(px(6.))
                    .bg(p.warn_soft)
                    .text_color(p.warn)
                    .text_size(px(12.))
                    .child(glyph("octagon-pause", 14., p.warn))
                    .child(div().flex_1().child(if response { "The response is held here. Change it, then let it go on to the client." } else { "The request is held here. Change it, then send it on to the server." })),
            )
            .child(label(if response { "Status" } else { "URL" }, &p))
            .child(Input::new(&self.line).font_family(MONO_FONT))
            .when(self.held.binary, |el| el.child(div().text_size(px(11.5)).text_color(p.text3).child("The body is binary and goes on unchanged unless you type a new one.")))
            .child(self.fields.render(&p))
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(Button::new("abort").danger().outline().small().label("Abort").on_click(cx.listener(|this, _, window, cx| this.resume(true, window, cx))))
                    .child(Button::new("resume").primary().small().icon(icon("play")).label("Continue").on_click(cx.listener(|this, _, window, cx| this.resume(false, window, cx)))),
            )
    }
}
