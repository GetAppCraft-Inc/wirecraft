//! Two exchanges side by side in one list of changes.

use std::ops::Range;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use wirecraft_core::Flow;
use wirecraft_core::store::Headers;

use super::widgets::{mono, pill, sheet, tabs};
use super::*;
use crate::diff::{self, Line};
use crate::theme::MONO_FONT;

const PARTS: [&str; 4] = ["Request headers", "Request body", "Response headers", "Response body"];

pub struct DiffView {
    ws: Entity<Workspace>,
    sides: [wirecraft_core::FlowSummary; 2],
    parts: [Vec<Line>; 4],
    part: usize,
    scroll: UniformListScrollHandle,
}

fn head(first: String, h: &Headers) -> String {
    // the order of headers means nothing, and sorting lines equal ones up
    let mut rows: Vec<String> = h.iter().map(|(k, v)| format!("{}: {v}", k.to_lowercase())).collect();
    rows.sort();
    format!("{first}\n{}", rows.join("\n"))
}

fn body(b: &[u8], h: &Headers) -> String {
    let d = wirecraft_core::proxy::decoded_body(b, h).0;
    match std::str::from_utf8(&d) {
        Ok(s) => diff::normalise(s),
        Err(_) => format!("(binary, {} bytes)", d.len()),
    }
}

fn changed(l: &[Line]) -> usize {
    l.iter().filter(|l| !matches!(l, Line::Same(..))).count()
}

impl DiffView {
    pub fn new(ws: Entity<Workspace>, a: Flow, b: Flow, _: &mut Context<Self>) -> Self {
        let parts = |f: &Flow| {
            [
                head(format!("{} {}", f.summary.method, format::full_url(&f.summary)), &f.req_headers),
                body(&f.req_body, &f.req_headers),
                head(f.summary.status.map_or_else(|| "no response".into(), |s| s.to_string()), &f.resp_headers),
                body(&f.resp_body, &f.resp_headers),
            ]
        };
        let (x, y) = (parts(&a), parts(&b));
        let parts: [Vec<Line>; 4] = std::array::from_fn(|i| diff::lines(&x[i], &y[i]));
        // start where the most telling difference is: the response body, if it has one
        let part = [3, 2, 1, 0].into_iter().find(|i| changed(&parts[*i]) > 0).unwrap_or(3);
        Self { ws, sides: [a.summary, b.summary], parts, part, scroll: UniformListScrollHandle::new() }
    }
}

impl Render for DiffView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let me = cx.entity();
        let side = |f: &wirecraft_core::FlowSummary, name: &'static str, color: Hsla, soft: Hsla| {
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(pill(name, color, soft))
                .child(div().text_color(p.text3).text_size(px(11.)).child(format!("#{}", f.id)))
                .child(mono().text_size(px(11.5)).text_color(p.status(f.status)).child(f.status.map_or("—".into(), |s| s.to_string())))
                .child(mono().min_w_0().truncate().text_size(px(11.5)).child(format!("{} {}", f.method, format::full_url(f))))
        };
        let strip = tabs(
            "diff-tabs",
            PARTS.iter().enumerate().map(|(i, n)| (i, SharedString::from(*n), Some(changed(&self.parts[i])))),
            self.part,
            &p,
            move |i, _, cx| {
                me.update(cx, |this, cx| {
                    this.part = i;
                    this.scroll.scroll_to_item(0, ScrollStrategy::Top);
                    cx.notify();
                })
            },
        );
        let lines = &self.parts[self.part];
        let list = if changed(lines) == 0 {
            div().p_4().text_size(px(12.5)).text_color(p.text2).child("No differences in this part.").into_any_element()
        } else {
            let list = uniform_list(
                "diff",
                lines.len(),
                cx.processor(move |this, range: Range<usize>, _, _| {
                    range
                        .map(|i| {
                            let (a, b, sign, text, color, bg) = match &this.parts[this.part][i] {
                                Line::Same(a, b, t) => (Some(*a), Some(*b), " ", t, p.text2, transparent_black()),
                                Line::Del(a, t) => (Some(*a), None, "−", t, p.bad, p.bad_soft),
                                Line::Add(b, t) => (None, Some(*b), "+", t, p.ok, p.ok_soft),
                            };
                            let num = |n: Option<usize>| div().w(px(44.)).flex_none().text_right().text_color(p.text3).child(n.map(|n| n.to_string()).unwrap_or_default());
                            h_flex()
                                .h(px(19.))
                                .w_full()
                                .gap_2()
                                .bg(bg)
                                .font_family(MONO_FONT)
                                .text_size(px(11.5))
                                .child(num(a))
                                .child(num(b))
                                .child(div().w(px(10.)).flex_none().text_color(color).child(sign))
                                .child(div().flex_1().min_w_0().truncate().text_color(color).child(text.clone()))
                                .into_any_element()
                        })
                        .collect()
                }),
            )
            .size_full()
            .track_scroll(&self.scroll);
            div().size_full().relative().child(list).vertical_scrollbar(&self.scroll).into_any_element()
        };
        let content = v_flex()
            .size_full()
            .child(h_flex().h(px(38.)).flex_none().px_4().gap_4().child(side(&self.sides[0], "Before", p.bad, p.bad_soft)).child(side(&self.sides[1], "After", p.ok, p.ok_soft)))
            .child(h_flex().h(px(32.)).flex_none().px_2().bg(p.raised).border_y_1().border_color(p.line).child(strip))
            .child(div().flex_1().min_h_0().py_1().child(list));
        let ws = self.ws.clone();
        sheet("diff-view", "file-diff", "Compare requests", size(px(1100.), px(720.)), div(), content, move |_, window, cx| ws.update(cx, |w, cx| w.close_overlay(window, cx)), cx)
    }
}
