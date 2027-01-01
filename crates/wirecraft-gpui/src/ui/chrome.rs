//! Title bar with the tools, status bar, and the list of shortcuts.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::rules::Kind;
use super::widgets::{dot, glyph, icon_button, mono};
use super::*;
use crate::assets::icon;
use crate::updater::State;

impl Workspace {
    pub(super) fn render_toolbar(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        // names disappear before buttons do
        let compact = width < 1240.;
        let recording = self.engine.store.recording();
        let rules = self.engine.rules();
        let counts = rules.active_counts();
        let port = self.status.addr.map_or(self.status.port, |a| a.port());
        let theme = self.engine.settings().theme;

        let record = h_flex()
            .id("record")
            .occlude()
            .h(px(26.))
            .px(px(10.))
            .gap(px(7.))
            .rounded(px(6.))
            .cursor_pointer()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .bg(if recording { p.bad_soft } else { p.sunken })
            .text_color(if recording { p.bad } else { p.text2 })
            .hover(|s| s.opacity(0.85))
            // not animated: that would redraw the whole window all day long
            .child(dot(8., if recording { p.bad } else { p.text3 }))
            .when(!compact, |el| el.child(if recording { "Recording" } else { "Stopped" }))
            .tooltip(tip(if recording { "Stop recording" } else { "Start recording" }, &ToggleRecording))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_recording(cx)));

        let tool = |id: &'static str, name: &str, label: &'static str, n: usize| {
            Button::new(id)
                .ghost()
                .small()
                .icon(icon(name))
                .when(!compact, |b| b.label(if n > 0 { format!("{label} {n}") } else { label.to_string() }))
                .when(compact, |b| b.tooltip(label))
                .selected(n > 0)
        };
        let kinds = [
            (Kind::MapLocal, "map-pin", "Map local", counts["mapLocal"]),
            (Kind::MapRemote, "route", "Map remote", counts["mapRemote"]),
            (Kind::Rewrite, "wand-sparkles", "Rewrite", counts["rewrite"]),
            (Kind::Scripts, "code-xml", "Scripts", counts["scripts"]),
            (Kind::Block, "ban", "Block", counts["block"]),
        ];
        let ws = cx.entity();
        let rules_menu = move |mut m: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
            for (kind, name, label, n) in kinds {
                let ws = ws.clone();
                let text = if n > 0 { format!("{label} ({n} on)") } else { label.to_string() };
                m = m.item(PopupMenuItem::new(text).icon(icon(name)).on_click(move |_, window, cx| ws.update(cx, |t, cx| t.open_rules(kind, None, window, cx))));
            }
            m
        };
        let pair = self.multi.len() == 2;
        let tools = h_flex()
            .gap(px(1.))
            .flex_none()
            .child(tool("breakpoints", "octagon-pause", "Breakpoints", counts["breakpoints"]).on_click(cx.listener(|this, _, window, cx| this.open_rules(Kind::Breakpoints, None, window, cx))))
            .child(tool("rules", "list-checks", "Rules", kinds.iter().map(|k| k.3).sum()).dropdown_caret(true).dropdown_menu(rules_menu))
            .child(tool("throttle", "timer", "Throttle", rules.throttle.enabled as usize).on_click(cx.listener(|this, _, window, cx| this.open_rules(Kind::Throttle, None, window, cx))))
            .child(tool("compose", "send", "Compose", 0).on_click(cx.listener(|this, _, window, cx| this.open_compose(None, window, cx))))
            .child(
                tool("compare", "file-diff", "Compare", 0)
                    .disabled(!pair)
                    .tooltip(if pair { "Compare the two selected requests" } else { "Select two requests to compare them" })
                    .on_click(cx.listener(|this, _, window, cx| this.compare(window, cx))),
            );

        let on = self.engine.owns_system_proxy();
        let system_proxy = self.system_proxy_supported.then(|| {
            Button::new("system-proxy")
                .ghost()
                .small()
                .icon(icon("plug"))
                .when(!compact, |b| b.label("System proxy"))
                .selected(on)
                .tooltip(if on { "The traffic of this computer goes through WireCraft. Click to stop that." } else { "Send the traffic of this computer through WireCraft" })
                .on_click(cx.listener(|this, _, window, cx| this.toggle_system_proxy(window, cx)))
        });

        let (shield, shield_color, shield_text) = match self.trusted {
            Some(true) => ("shield-check", p.ok, "Certificate trusted"),
            Some(false) => ("shield-alert", p.warn, "Certificate not trusted"),
            None => ("shield", p.text3, "Certificate"),
        };
        let status = h_flex()
            .id("proxy-status")
            .occlude()
            .h(px(26.))
            .px(px(10.))
            .gap_2()
            .rounded(px(6.))
            .cursor_pointer()
            .bg(p.sunken)
            .border_1()
            .border_color(p.line)
            .hover(|s| s.border_color(p.strong))
            .text_size(px(11.5))
            .child(dot(7., if self.status.running() { p.ok } else { p.bad }))
            .child(mono().child(format!(":{port}")))
            .child(div().w(px(1.)).h(px(14.)).bg(p.border))
            .child(glyph(shield, 13., shield_color))
            .when(!compact, |el| el.child(div().text_color(p.text2).child(shield_text)))
            .on_click(cx.listener(|this, _, window, cx| {
                let page = if this.status.running() { setup::Page::Certificate } else { setup::Page::General };
                this.open_setup(page, window, cx);
            }));

        let (theme_icon, next, theme_tip) = match theme.as_str() {
            "dark" => ("moon", "light", "Theme: dark"),
            "light" => ("sun", "system", "Theme: light"),
            _ => ("sun-moon", "dark", "Theme: follows the system"),
        };
        TitleBar::new()
            .h(px(42.))
            .bg(p.raised)
            .border_color(p.border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(6.))
                    .pr_2()
                    .child(img("logo-small.webp").size(px(24.)).flex_none())
                    .when(width >= 1400., |el| el.child(div().mr_1().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("WireCraft")))
                    .child(record)
                    .child(
                        icon_button("live", if self.flows.paused { "play" } else { "pause" }, if self.flows.paused { "Resume the live table (Space)" } else { "Pause the live table (Space)" })
                            .selected(self.flows.paused)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_live(cx))),
                    )
                    .child(icon_button("clear", "trash", format!("Clear all ({})", key_label("secondary-shift-x"))).on_click(cx.listener(|this, _, window, cx| this.clear(window, cx))))
                    .child(div().w(px(1.)).h(px(20.)).flex_none().bg(p.border))
                    .child(tools)
                    .child(div().flex_1())
                    .children(self.render_update_button(cx))
                    .children(system_proxy)
                    .child(status)
                    .child(icon_button("palette", "search", format!("Search or run a command ({})", key_label("secondary-k"))).on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx))))
                    .child(icon_button("theme", theme_icon, theme_tip).on_click(cx.listener(move |this, _, _, cx| this.set_theme(next, cx))))
                    .child(icon_button("settings", "settings", "Setup & settings").on_click(cx.listener(|this, _, window, cx| this.open_setup(setup::Page::General, window, cx)))),
            )
            .into_any_element()
    }

    /// Appears only when there is something to do or to watch.
    fn render_update_button(&self, cx: &mut Context<Self>) -> Option<Button> {
        let b = Button::new("update").small().icon(icon("download"));
        Some(match &self.update {
            State::Ready(r, _) => b.primary().label("Restart to update").tooltip(format!("Install WireCraft {}", r.version)).on_click(cx.listener(|this, _, window, cx| this.install_update(window, cx))),
            State::Downloading(r, at) => b.ghost().label(format!("{:.0}%", at * 100.)).tooltip(format!("Downloading WireCraft {}", r.version)),
            State::Available(r) => {
                let page = r.page();
                b.primary().label(format!("{} is available", r.version)).tooltip("Open the download page").on_click(move |_, _, cx| cx.open_url(&page))
            }
            _ => return None,
        })
    }

    pub(super) fn render_status_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let selected = self.multi.len();
        let item = |name: &str, text: String| h_flex().gap(px(5.)).child(glyph(name, 11., p.text3)).child(text);
        let rules = self.engine.rules();
        h_flex()
            .h(px(25.))
            .flex_none()
            .w_full()
            .px_3()
            .gap_4()
            .bg(p.raised)
            .border_t_1()
            .border_color(p.border)
            .text_size(px(11.))
            .text_color(p.text2)
            .child(h_flex().gap(px(6.)).child(dot(6., if self.status.running() { p.ok } else { p.bad })).child(match (&self.status.error, self.status.addr) {
                (Some(e), _) => e.clone(),
                (_, Some(a)) => format!("Listening on {a}"),
                _ => "Not running".into(),
            }))
            .when(self.engine.owns_system_proxy(), |el| el.child(item("plug", "System proxy on".into())))
            .when(rules.throttle.enabled, |el| el.child(item("timer", format!("Throttled: {}", rules.throttle.preset)).text_color(p.warn)))
            .when(!self.paused.is_empty(), |el| {
                el.child(
                    Button::new("resume-all")
                        .ghost()
                        .xsmall()
                        .icon(icon("circle-pause"))
                        .label(format!("{} paused · Resume all", self.paused.len()))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.engine.breaks.resume_all();
                            this.paused.clear();
                            cx.notify();
                        })),
                )
            })
            .child(div().flex_1())
            .when(selected > 1, |el| el.child(format!("{selected} selected")))
            .child(item("activity", format!("{:.0}/s", self.rate)))
            .child(item("arrow-up-down", format!("{} requests", format::int(self.flows.len()))))
            .child(item("hard-drive", format::bytes(self.bytes)))
            .child(Button::new("version").ghost().xsmall().label(format!("v{}", engine::VERSION)).tooltip("About this version and updates").on_click(cx.listener(|this, _, window, cx| this.open_setup(setup::Page::Updates, window, cx))))
            .child(
                icon_button(
                    "layout",
                    if self.saved.inspector_below || self.cramped { "panel-bottom" } else { "panel-right" },
                    if self.cramped { "In a window this narrow the inspector stays below" } else { "Move the inspector to the side or below" },
                )
                .xsmall()
                .disabled(self.cramped)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.saved.inspector_below = !this.saved.inspector_below;
                    cx.notify();
                })),
            )
            .into_any_element()
    }
}

/// A tooltip naming its shortcut.
fn tip(text: &'static str, action: &dyn Action) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static + use<> {
    let action = action.boxed_clone();
    move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text).action(action.as_ref(), Some("Workspace")).build(window, cx)
}

pub fn key_label(k: &str) -> String {
    let secondary = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
    k.split(" / ")
        .map(|k| {
            k.split('-')
                .map(|part| match part {
                    "secondary" => secondary.into(),
                    "shift" => "Shift".into(),
                    "up" => "↑".into(),
                    "down" => "↓".into(),
                    "escape" => "Esc".into(),
                    "delete" => "Del".into(),
                    x if x.len() == 1 => x.to_uppercase(),
                    x => x[..1].to_uppercase() + &x[1..],
                })
                .collect::<Vec<_>>()
                .join("+")
        })
        .collect::<Vec<_>>()
        .join("  ")
}

pub fn keycap(k: &str, p: &crate::theme::Pal) -> Div {
    mono().px(px(6.)).py(px(1.)).rounded(px(4.)).bg(p.sunken).border_1().border_color(p.border).text_size(px(10.5)).text_color(p.text2).child(key_label(k))
}

pub fn shortcuts(cx: &mut Context<Workspace>) -> AnyElement {
    let p = pal(cx);
    let half = SHORTCUTS.len().div_ceil(2);
    let column = |rows: &'static [(&'static str, &'static str)]| {
        v_flex().flex_1().children(rows.iter().map(|(k, what)| h_flex().h(px(30.)).justify_between().text_size(px(12.5)).child(*what).child(keycap(k, &p))))
    };
    let body = h_flex().items_start().p_5().gap_8().child(column(&SHORTCUTS[..half])).child(column(&SHORTCUTS[half..]));
    let close = cx.listener(|this, _: &ClickEvent, window, cx| this.close_overlay(window, cx));
    widgets::sheet("shortcuts", "keyboard", "Keyboard shortcuts", size(px(760.), px(440.)), div(), body, close, cx).on_click(|_, _, cx| cx.stop_propagation()).into_any_element()
}
