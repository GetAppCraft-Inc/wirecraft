//! Where traffic comes from: pinned requests, favourites, apps, domains and devices, and saved sessions.


use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::widgets::{bad, glyph, icon_button, job, notify, ok};
use super::*;
use crate::assets::icon;
use crate::theme::{MONO_FONT, Pal};

/// A busy capture has thousands of hosts; nobody scrolls through them here.
const MAX_CHILDREN: usize = 60;

impl Workspace {
    pub(super) fn render_sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let seg = [(Grouping::App, "App"), (Grouping::Domain, "Domain"), (Grouping::Device, "Device")].map(|(g, name)| {
            let on = self.grouping == g;
            div()
                .id(name)
                .role(Role::Tab)
                .aria_label(name)
                .flex_1()
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .when(on, |el| el.bg(p.panel).shadow_sm())
                .text_color(if on { p.text } else { p.text2 })
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.grouping = g;
                    this.count(cx);
                }))
        });
        let mut rows: Vec<AnyElement> = vec![];
        self.pinned_rows(&p, &mut rows, cx);
        self.favourite_rows(&p, &mut rows, cx);
        self.source_rows(&p, &mut rows, cx);
        self.session_rows(&p, &mut rows, cx);
        v_flex()
            .size_full()
            .bg(p.raised)
            .child(
                v_flex()
                    .p_2()
                    .gap_2()
                    .child(h_flex().p(px(2.)).gap(px(2.)).rounded(px(7.)).bg(p.sunken).border_1().border_color(p.line).children(seg))
                    .child(Input::new(&self.find).h(px(28.)).text_size(px(12.)).prefix(glyph("search", 12., p.text3)).cleanable(true)),
            )
            .child(div().flex_1().min_h_0().child(v_flex().id("sources").size_full().px_2().pb_3().children(rows).overflow_y_scrollbar()))
            .into_any_element()
    }

    fn pinned_rows(&self, p: &Pal, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let mut pinned: Vec<u64> = self.flows.ctx.pinned.iter().copied().collect();
        if pinned.is_empty() {
            return;
        }
        pinned.sort_unstable();
        rows.push(heading("Pinned", pinned.len(), p).id("pinned").cursor_pointer().on_click(cx.listener(|this, _, _, cx| this.set_source(Source::Pinned, cx))).into_any_element());
        for f in pinned.iter().filter_map(|id| self.flows.get(*id)) {
            let id = f.id;
            let text = format!("{} {}", f.method, f.path);
            rows.push(
                row(("pinned-row", id).into(), 0, "pin", p.accent_text, text, true, None, self.selected == Some(id), p)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(id, window, cx);
                        if let Some(i) = this.flows.position(id) {
                            this.scroll.scroll_to_item(i, ScrollStrategy::Center);
                        }
                    }))
                    .into_any_element(),
            );
        }
    }

    fn favourite_rows(&self, p: &Pal, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let hosts = self.engine.settings().favourites;
        if hosts.is_empty() {
            return;
        }
        rows.push(heading("Favourites", hosts.len(), p).into_any_element());
        for (i, h) in hosts.into_iter().enumerate() {
            let s = Source::Host(h.clone());
            let on = self.flows.source.as_ref() == Some(&s);
            rows.push(
                row(("favourite", i).into(), 0, "star", p.warn, h.clone(), true, None, on, p)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_source(s.clone(), cx)))
                    .map(|el| self.host_menu(el, h, cx))
                    .into_any_element(),
            );
        }
    }

    fn host_menu(&self, el: Stateful<Div>, host: String, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ws = cx.entity();
        el.context_menu(move |menu, _, cx| {
            let favourite = ws.read(cx).engine.settings().favourites.contains(&host);
            let item = |name: &str, text: &str, run: fn(&mut Workspace, &str, &mut Window, &mut Context<Workspace>)| {
                let (ws, host) = (ws.clone(), host.clone());
                PopupMenuItem::new(text.to_string()).icon(icon(name)).on_click(move |_, window, cx| ws.update(cx, |this, cx| run(this, &host, window, cx)))
            };
            menu.item(item("star", if favourite { "Remove from favourites" } else { "Add to favourites" }, |t, h, _, cx| t.toggle_favourite(h, cx)))
                .item(item("copy", "Copy host", |t, h, w, cx| t.copy(h.to_string(), "Copied host", w, cx)))
                .separator()
                .item(item("lock-open", "Never decrypt", |t, h, w, cx| t.never_decrypt(h, w, cx)))
                .item(item("ban", "Block", |t, h, w, cx| t.block_host(h, w, cx)))
        })
    }

    fn source_rows(&self, p: &Pal, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let g = self.grouping;
        let finding = !self.find.read(cx).value().is_empty();
        rows.push(heading("Sources", self.flows.len(), p).into_any_element());
        if self.groups.is_empty() {
            let text = if finding { "No matching sources" } else { "Sources appear here as traffic arrives." };
            rows.push(div().px_2().py_1().text_size(px(11.5)).text_color(p.text3).child(text).into_any_element());
        }
        for (i, group) in self.groups.iter().enumerate() {
            let fold = format!("{g:?} {}", group.key);
            let open = finding || self.expanded.get(&fold).copied().unwrap_or(i == 0);
            let s = Source::Group(g, group.key.clone(), None);
            let on = self.flows.source.as_ref() == Some(&s);
            let name = match (g, group.key.as_str()) {
                (Grouping::Domain, _) => "globe",
                (Grouping::Device, "This computer") => "monitor",
                (_, k) if k.starts_with("WireCraft") => "repeat",
                (Grouping::Device, _) => "smartphone",
                (_, k) if ["curl", "wget", "python", "node", "http"].iter().any(|c| k.to_lowercase().starts_with(c)) => "square-terminal",
                _ => "app-window",
            };
            rows.push(
                row(("group", i).into(), 0, name, if on { p.accent_text } else { p.text2 }, group.key.clone(), false, Some(group.count), on, p)
                    .child(
                        div()
                            .id("fold")
                            .absolute()
                            .left_0()
                            .h_full()
                            .w(px(18.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(glyph(if open { "chevron-down" } else { "chevron-right" }, 11., p.text3))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.expanded.insert(fold.clone(), !open);
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.set_source(s.clone(), cx)))
                    .into_any_element(),
            );
            if !open {
                continue;
            }
            for (j, c) in group.children.iter().take(MAX_CHILDREN).enumerate() {
                let s = Source::Group(g, group.key.clone(), Some(c.key.clone()));
                let on = self.flows.source.as_ref() == Some(&s);
                let hosts = g != Grouping::Device;
                let (name, color) = match (hosts, c.tls) {
                    (false, _) => ("app-window", p.text3),
                    (_, true) => ("lock", p.text3),
                    _ => ("lock-open", p.warn),
                };
                let el = row(("entry", i * 1000 + j).into(), 1, name, color, c.key.clone(), hosts, Some(c.count), on, p)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_source(s.clone(), cx)));
                rows.push(if hosts { self.host_menu(el, c.key.clone(), cx).into_any_element() } else { el.into_any_element() });
            }
            if group.children.len() > MAX_CHILDREN {
                let more = group.children.len() - MAX_CHILDREN;
                rows.push(div().pl(px(38.)).py_1().text_size(px(11.)).text_color(p.text3).child(format!("{more} more: use the field above to find them")).into_any_element());
            }
        }
    }

    fn session_rows(&self, p: &Pal, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        rows.push(
            heading("Sessions", self.sessions.len(), p)
                .child(div().flex_1())
                .child(icon_button("import", "upload", "Import HAR or Charles session…").xsmall().on_click(cx.listener(|this, _, window, cx| this.import_dialog(window, cx))))
                .child(icon_button("save-session", "save", "Save this capture as a session").xsmall().on_click(cx.listener(|this, _, window, cx| this.name_session(window, cx))))
                .into_any_element(),
        );
        if let Some(input) = &self.session_name {
            rows.push(div().py_1().child(Input::new(input).small()).into_any_element());
        } else if self.sessions.is_empty() {
            rows.push(div().px_2().text_size(px(11.5)).text_color(p.text3).child("Save a capture to open it again later.").into_any_element());
        }
        for (i, s) in self.sessions.iter().enumerate() {
            let (path, gone) = (s.path.clone(), s.path.clone());
            let ws = cx.entity();
            rows.push(
                row(("session", i).into(), 0, "file-text", p.text2, s.name.clone(), false, None, false, p)
                    .child(div().text_size(px(10.5)).text_color(p.text3).child(format!("{} · {}", format::bytes(s.size), format::when(s.modified))))
                    .on_click(cx.listener(move |this, _, window, cx| this.import(vec![path.clone()], window, cx)))
                    .context_menu(move |menu, _, _| {
                        let (ws, path) = (ws.clone(), gone.clone());
                        menu.item(PopupMenuItem::new("Delete this session").icon(icon("trash")).danger().on_click(move |_, window, cx| {
                            ws.update(cx, |this, cx| {
                                match engine::delete_session(&path) {
                                    Ok(()) => this.refresh_sessions(window, cx),
                                    Err(e) => notify(bad, "Couldn't delete the session", e, window, cx),
                                };
                            })
                        }))
                    })
                    .into_any_element(),
            );
        }
    }

    fn name_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let default = chrono::Local::now().format("Capture %Y-%m-%d %H-%M").to_string();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Name, then Enter").default_value(default));
        input.update(cx, |i, cx| i.focus(window, cx));
        cx.subscribe_in(&input, window, |this, input, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => {
                let name = input.read(cx).value().to_string();
                this.session_name = None;
                this.focus.clone().focus(window, cx);
                let saved = name.clone();
                job(&this.engine, window, cx, move |e| e.save_session(&name), move |this, r, window, cx| {
                    match r {
                        Ok(()) => notify(ok, "Session saved", saved, window, cx),
                        Err(e) => notify(bad, "Couldn't save the session", e, window, cx),
                    }
                    this.refresh_sessions(window, cx);
                });
                cx.notify();
            }
            InputEvent::Blur => {
                this.session_name = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        self.session_name = Some(input);
        cx.notify();
    }
}

fn heading(text: &'static str, n: usize, p: &Pal) -> Div {
    h_flex()
        .h(px(26.))
        .mt_2()
        .px_1()
        .gap(px(6.))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text3)
        .child(text.to_uppercase())
        .when(n > 0, |el| el.child(div().font_weight(FontWeight::NORMAL).child(format::int(n))))
}

#[allow(clippy::too_many_arguments)]
fn row(id: ElementId, depth: usize, name: &str, color: Hsla, text: String, mono: bool, n: Option<usize>, on: bool, p: &Pal) -> Stateful<Div> {
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        .aria_selected(on)
        .relative()
        .h(px(25.))
        .pl(px(18. + 16. * depth as f32))
        .pr(px(6.))
        .gap(px(7.))
        .rounded(px(5.))
        .cursor_pointer()
        .text_size(px(12.))
        .when(on, |el| el.bg(p.selected))
        .when(!on, |el| el.hover(|s| s.bg(p.hover)))
        .child(glyph(name, 13., color))
        .child(div().flex_1().min_w_0().truncate().when(mono, |el| el.font_family(MONO_FONT).text_size(px(11.))).child(text))
        .when_some(n, |el, n| el.child(div().text_size(px(10.5)).text_color(p.text3).child(format::int(n))))
}

