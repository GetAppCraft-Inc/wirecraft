//! Small building blocks shared by every panel.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::assets::icon;
use crate::engine::Engine;
use crate::theme::{MONO_FONT, Pal, pal};

pub fn icon_button(id: impl Into<ElementId>, name: &str, tip: impl Into<SharedString>) -> Button {
    Button::new(id).ghost().small().icon(icon(name)).tooltip(tip)
}

pub fn glyph(name: &str, size: f32, color: Hsla) -> impl IntoElement {
    icon(name).size(px(size)).text_color(color).flex_none()
}

pub fn dot(size: f32, color: Hsla) -> Div {
    div().size(px(size)).rounded_full().bg(color).flex_none()
}

pub fn mono() -> Div {
    div().font_family(MONO_FONT)
}

/// A small rounded label.
pub fn pill(text: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
    h_flex().h(px(18.)).px(px(6.)).gap_1().rounded(px(4.)).bg(bg).text_color(fg).text_size(px(10.5)).font_weight(FontWeight::MEDIUM).flex_none().child(text.into())
}

/// One of a row of values to choose from.
pub fn chip(id: impl Into<ElementId>, text: impl Into<SharedString>, on: bool, p: &Pal) -> Stateful<Div> {
    let p = *p;
    let text = text.into();
    h_flex()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(text.clone())
        .aria_selected(on)
        .h(px(26.))
        .px(px(10.))
        .flex_none()
        .rounded(px(6.))
        .border_1()
        .border_color(if on { p.accent } else { p.border })
        .bg(if on { p.accent_soft } else { p.raised })
        .text_color(if on { p.accent_text } else { p.text2 })
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .when(!on, |el| el.hover(|s| s.bg(p.hover).text_color(p.text)))
        .child(text)
}

pub fn label(text: impl Into<SharedString>, p: &Pal) -> Div {
    div().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child(text.into())
}

/// The message in the middle of an empty panel.
pub fn empty(name: &str, title: impl Into<SharedString>, body: impl Into<SharedString>, p: &Pal) -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_6()
        .child(
            div().size(px(44.)).flex().items_center().justify_center().rounded(px(12.)).bg(p.raised).border_1().border_color(p.border).child(glyph(name, 20., p.text2)),
        )
        .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(div().max_w(px(400.)).text_center().text_size(px(12.5)).text_color(p.text2).child(body.into()))
}

pub fn notify(kind: fn(SharedString) -> Notification, title: impl Into<SharedString>, body: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    window.push_notification(kind(body.into()).title(title), cx);
}

pub fn ok(m: SharedString) -> Notification {
    Notification::success(m)
}
pub fn info(m: SharedString) -> Notification {
    Notification::info(m)
}
pub fn bad(m: SharedString) -> Notification {
    Notification::error(m)
}

/// Run something slow off the main thread, then hand its result to the view.
pub fn job<V: 'static, T: Send + 'static>(
    engine: &Arc<Engine>,
    window: &mut Window,
    cx: &mut Context<V>,
    work: impl FnOnce(&Engine) -> T + Send + 'static,
    done: impl FnOnce(&mut V, T, &mut Window, &mut Context<V>) + 'static,
) {
    let engine = engine.clone();
    let task = cx.background_spawn(async move { work(&engine) });
    cx.spawn_in(window, async move |this, cx| {
        let r = task.await;
        let _ = this.update_in(cx, |v, window, cx| done(v, r, window, cx));
    })
    .detach();
}

/// The frame every large panel over the workspace uses: a title row, then `body`.
#[expect(clippy::too_many_arguments, reason = "each part of the frame is set once per panel")]
pub fn sheet(
    id: &'static str,
    name: &str,
    title: impl Into<SharedString>,
    size: Size<Pixels>,
    actions: impl IntoElement,
    body: impl IntoElement,
    close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    v_flex()
        .id(id)
        .occlude()
        // a click outside closes the panel, one inside it doesn't
        .on_click(|_, _, cx| cx.stop_propagation())
        .w(size.width)
        .h(size.height)
        .max_w(relative(0.96))
        .max_h(relative(0.94))
        .overflow_hidden()
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
        .rounded(px(12.))
        .shadow_xl()
        .child(
            h_flex()
                .h(px(46.))
                .flex_none()
                .px_4()
                .gap_2()
                .bg(p.raised)
                // the frame doesn't clip its corners
                .rounded_t(px(11.))
                .border_b_1()
                .border_color(p.border)
                .child(glyph(name, 16., p.accent_text))
                .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(title.into()))
                .child(div().flex_1())
                .child(actions)
                .child(icon_button("close-sheet", "close", "Close (Esc)").on_click(close)),
        )
        .child(div().flex_1().min_h_0().child(body))
}

/// Name and value rows, as in the headers tab.
pub fn key_values<'a>(id: &'static str, rows: impl IntoIterator<Item = (&'a str, &'a str)>, p: &Pal) -> AnyElement {
    let mut rows = rows.into_iter().enumerate().peekable();
    if rows.peek().is_none() {
        return div().p_3().text_size(px(12.)).text_color(p.text3).child("None").into_any_element();
    }
    let p = *p;
    v_flex()
        .py_1()
        .children(rows.map(|(i, (k, v))| {
            let copy = v.to_string();
            h_flex()
                .id((id, i))
                .group("kv")
                .items_start()
                .px_3()
                .py(px(3.))
                .gap_3()
                .text_size(px(11.5))
                .line_height(px(17.))
                .font_family(MONO_FONT)
                .hover(|s| s.bg(p.hover))
                .child(div().w(px(150.)).flex_none().text_color(p.key).truncate().child(k.to_string()))
                .child(div().flex_1().min_w_0().child(v.to_string()))
                .child(
                    div().invisible().group_hover("kv", |s| s.visible()).flex_none().child(
                        Button::new((id, i)).ghost().xsmall().icon(icon("copy")).tooltip("Copy value").on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))),
                    ),
                )
        }))
        .into_any_element()
}

/// Tabs drawn as plain words with an underline, and a count after each.
pub fn tabs<T: Copy + PartialEq + 'static>(
    id: &'static str,
    items: impl IntoIterator<Item = (T, SharedString, Option<usize>)>,
    active: T,
    p: &Pal,
    pick: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let p = *p;
    h_flex().h_full().gap_1().children(items.into_iter().enumerate().map(move |(i, (t, name, n))| {
        let on = t == active;
        let pick = pick.clone();
        h_flex()
            .id((id, i))
            .role(Role::Tab)
            .aria_label(name.clone())
            .aria_selected(on)
            .h_full()
            .px_2()
            .gap(px(5.))
            .cursor_pointer()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .border_b_2()
            .border_color(if on { p.accent } else { transparent_black() })
            .text_color(if on { p.text } else { p.text2 })
            .hover(|s| s.text_color(p.text))
            .child(name)
            .when_some(n, |el, n| el.child(div().text_size(px(10.5)).text_color(p.text3).child(n.to_string())))
            .on_click(move |_, window, cx| pick(t, window, cx))
    }))
}
