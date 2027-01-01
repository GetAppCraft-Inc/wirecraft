//! The request table.

use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wirecraft_core::{FlowState, FlowSummary};

use super::model::Col;
use super::rules::Kind;
use super::widgets::{dot, empty, glyph, mono, pill};
use super::*;
use crate::assets::icon;
use crate::theme::{MONO_FONT, Pal};

pub const ROW: f32 = 24.;
/// Narrower than this, the inspector goes below the table.
const MIN_TABLE: f32 = 380.;

struct Column {
    col: Col,
    /// Name in the saved state; an empty title is described by this as well.
    key: &'static str,
    title: &'static str,
    /// Host and path (0) share what is left.
    width: f32,
    right: bool,
}

const fn column(col: Col, key: &'static str, title: &'static str, width: f32, right: bool) -> Column {
    Column { col, key, title, width, right }
}

const COLUMNS: [Column; 11] = [
    column(Col::Id, "id", "#", 54., true),
    column(Col::Tls, "tls", "", 24., false),
    column(Col::Method, "method", "Method", 68., false),
    column(Col::Status, "status", "Status", 64., false),
    column(Col::Host, "host", "Host", 0., false),
    column(Col::Path, "path", "Path", 0., false),
    column(Col::Type, "type", "Type", 54., false),
    column(Col::Size, "size", "Size", 64., true),
    column(Col::Duration, "duration", "Duration", 68., true),
    column(Col::Time, "time", "Time", 70., false),
    column(Col::Client, "client", "Client", 110., false),
];

impl Workspace {
    fn columns(&self) -> impl Iterator<Item = &'static Column> + use<> {
        let hidden = self.saved.hidden_columns.clone();
        // what gives way when it gets tight: the client (the sidebar says the same), then the type
        let dropped: &[Col] = match self.room {
            r if r < 520. => &[Col::Client, Col::Type, Col::Duration, Col::Size],
            r if r < 600. => &[Col::Client, Col::Type, Col::Duration],
            r if r < 720. => &[Col::Client, Col::Type],
            r if r < 900. => &[Col::Client],
            _ => &[],
        };
        COLUMNS.iter().filter(move |c| !hidden.iter().any(|h| h == c.key) && !dropped.contains(&c.col))
    }

    pub(super) fn render_main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let (side, wide) = (self.saved.sidebar_width, self.saved.inspector_width);
        let left = f32::from(window.viewport_size().width) - if self.saved.sidebar { side } else { 0. };
        // a small window has no room for both of them next to each other
        self.cramped = left - wide < MIN_TABLE - 1.;
        let below = self.saved.inspector_below || self.cramped;
        self.room = if below { left } else { left - wide };
        let ws = cx.entity().downgrade();
        let remember = move |set: fn(&mut UiState, &[Pixels])| {
            let ws = ws.clone();
            move |state: &Entity<ResizableState>, _: &mut Window, cx: &mut App| {
                let sizes = state.read(cx).sizes().clone();
                let _ = ws.update(cx, |this, cx| {
                    set(&mut this.saved, &sizes);
                    cx.notify();
                });
            }
        };
        let table = self.render_table(cx);
        let inspector = self.render_inspector(window, cx);
        let center = if below {
            v_resizable("center-v")
                .child(resizable_panel().size_range(px(120.)..px(4000.)).child(table))
                .child(resizable_panel().size(px(340.)).size_range(px(160.)..px(4000.)).child(inspector))
        } else {
            h_resizable("center-h")
                .on_resize(remember(|s, sizes| s.inspector_width = sizes.last().map_or(s.inspector_width, |w| f32::from(*w))))
                .child(resizable_panel().size_range(px(MIN_TABLE)..px(4000.)).child(table))
                .child(resizable_panel().size(px(wide)).size_range(px(340.)..px(1400.)).fixed().child(inspector))
        };
        let sidebar = self.saved.sidebar.then(|| self.render_sidebar(cx));
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(p.panel)
            .child(match sidebar {
                Some(s) => h_resizable("outer")
                    .on_resize(remember(|s, sizes| s.sidebar_width = sizes.first().map_or(s.sidebar_width, |w| f32::from(*w))))
                    .child(resizable_panel().size(px(side)).size_range(px(170.)..px(420.)).fixed().child(s))
                    .child(resizable_panel().child(center))
                    .into_any_element(),
                None => center.into_any_element(),
            })
            .into_any_element()
    }

    fn render_table(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let n = self.flows.visible.len();
        let sort = self.flows.sort;
        let ws = cx.entity();
        let head = h_flex()
            .h(px(28.))
            .flex_none()
            .pl_2()
            .pr(px(28.))
            .relative()
            .bg(p.raised)
            .border_b_1()
            .border_color(p.border)
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .children(self.columns().map(|c| {
                let on = sort.0 == c.col;
                cell(c)
                    .id(c.key)
                    .gap_1()
                    .text_color(if on { p.text } else { p.text2 })
                    .when(c.col != Col::Tls, |el| {
                        el.cursor_pointer().hover(|s| s.text_color(p.text)).on_click(cx.listener(|this, _, _, cx| {
                            this.flows.sort = if this.flows.sort.0 == c.col { (c.col, !this.flows.sort.1) } else { (c.col, false) };
                            this.flows.refilter();
                            cx.notify();
                        }))
                    })
                    .when(c.col == Col::Tls, |el| el.child(glyph("lock", 11., p.text3)))
                    .child(c.title)
                    .when(on, |el| el.child(glyph(if sort.1 { "chevron-down" } else { "chevron-up" }, 11., p.accent_text)))
            }))
            .child(
                div().absolute().right(px(5.)).child(Button::new("columns").ghost().xsmall().icon(icon("settings-2")).tooltip("Columns").dropdown_menu_with_anchor(Anchor::TopRight, {
                    let ws = ws.clone();
                    move |mut menu, _, cx| {
                        let hidden = ws.read(cx).saved.hidden_columns.clone();
                        for c in COLUMNS.iter().filter(|c| c.col != Col::Id && c.col != Col::Path) {
                            let ws = ws.clone();
                            menu = menu.item(
                                PopupMenuItem::new(if c.title.is_empty() { "TLS" } else { c.title }).checked(!hidden.iter().any(|h| h == c.key)).on_click(
                                    move |_, _, cx| {
                                        ws.update(cx, |this, cx| {
                                            let h = &mut this.saved.hidden_columns;
                                            if h.iter().any(|k| k == c.key) { h.retain(|k| k != c.key) } else { h.push(c.key.into()) }
                                            cx.notify();
                                        })
                                    },
                                ),
                            );
                        }
                        menu
                    }
                })),
            );

        let body = if n == 0 {
            self.render_empty_table(&p, cx).into_any_element()
        } else {
            let list = uniform_list("rows", n, cx.processor(|this, range: Range<usize>, _, cx| this.render_rows(range, cx)))
                .size_full()
                .track_scroll(&self.scroll);
            div()
                .id("rows-menu")
                .size_full()
                .relative()
                .child(list)
                .vertical_scrollbar(&self.scroll)
                .context_menu(move |menu, window, cx| {
                    let Some(id) = ws.read(cx).menu_row else { return menu };
                    row_menu(menu, ws.clone(), id, window, cx)
                })
                .into_any_element()
        };

        let held = self.flows.held;
        v_flex()
            .id("flows")
            .key_context("Flows")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(p.panel)
            .on_action(cx.listener(|this, _: &ToggleLive, _, cx| this.toggle_live(cx)))
            .on_action(cx.listener(|this, _: &SelectNext, window, cx| this.step(1, false, window, cx)))
            .on_action(cx.listener(|this, _: &SelectPrev, window, cx| this.step(-1, false, window, cx)))
            .on_action(cx.listener(|this, _: &ExtendNext, window, cx| this.step(1, true, window, cx)))
            .on_action(cx.listener(|this, _: &ExtendPrev, window, cx| this.step(-1, true, window, cx)))
            .on_action(cx.listener(|this, _: &PageDown, window, cx| this.step(20, false, window, cx)))
            .on_action(cx.listener(|this, _: &PageUp, window, cx| this.step(-20, false, window, cx)))
            .on_action(cx.listener(|this, _: &SelectFirst, window, cx| this.step(isize::MIN / 2, false, window, cx)))
            .on_action(cx.listener(|this, _: &FollowEnd, _, cx| this.follow_end(cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.multi = this.flows.visible.iter().copied().collect();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &RepeatSelected, window, cx| {
                if let Some(id) = this.repeatable() {
                    this.replay(id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &EditSelected, window, cx| {
                if let Some(id) = this.repeatable() {
                    this.open_compose(Some(id), window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &BreakSelected, window, cx| {
                if let Some(id) = this.repeatable() {
                    this.rule_from(Kind::Breakpoints, id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &PinSelected, _, cx| {
                if let Some(id) = this.selected {
                    this.toggle_pin(id, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CompareSelected, window, cx| this.compare(window, cx)))
            .on_action(cx.listener(|this, _: &CopyCurl, window, cx| {
                if let Some(id) = this.repeatable() {
                    this.copy_as(id, copyas::Format::Curl, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CopyUrl, window, cx| this.copy_urls(window, cx)))
            .on_action(cx.listener(|this, _: &DeleteSelected, window, cx| {
                let ids: Vec<u64> = this.multi.iter().copied().collect();
                this.delete(ids, window, cx);
            }))
            .on_scroll(cx.listener(|_, _, window, cx| {
                // wait for the frame that applies the scrolling, then see where it ended
                cx.on_next_frame(window, |this, _, _| this.follow = this.scroll.is_scrolled_to_end().unwrap_or(true));
            }))
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .when(held > 0, |el| {
                el.child(
                    h_flex().absolute().bottom(px(16.)).w_full().justify_center().child(
                        Button::new("held")
                            .primary()
                            .small()
                            .icon(icon("arrow-down-to-line"))
                            .label(format!("{held} new request{}", if held == 1 { "" } else { "s" }))
                            .on_click(cx.listener(|this, _, _, cx| this.follow_end(cx))),
                    ),
                )
            })
            .into_any_element()
    }

    fn render_empty_table(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        if self.flows.paused && self.flows.held == self.flows.len() && self.flows.len() > 0 {
            return empty("pause", "The live table is paused", "New requests are captured and appear when you resume.".to_string(), p)
                .child(Button::new("resume-live").outline().small().label("Resume").on_click(cx.listener(|this, _, _, cx| this.follow_end(cx))));
        }
        if self.flows.len() > 0 {
            return empty("funnel", "No requests match", format!("{} captured requests are hidden by the current filter.", format::int(self.flows.len())), p).child(
                Button::new("clear-filters").outline().small().label("Clear filters").on_click(cx.listener(|this, _, window, cx| this.clear_filters(window, cx))),
            );
        }
        if let Some(e) = &self.status.error {
            return empty("circle-alert", "The proxy isn't running", e.clone(), p).child(
                Button::new("fix-port")
                    .primary()
                    .small()
                    .label("Choose another port")
                    .on_click(cx.listener(|this, _, window, cx| this.open_setup(setup::Page::General, window, cx))),
            );
        }
        let cmd = format!("curl -x http://127.0.0.1:{} {}https://example.com", self.status.port, if cfg!(windows) { "--ssl-no-revoke " } else { "" });
        let copy = cmd.clone();
        let on = self.engine.owns_system_proxy();
        let text = if on {
            "The system proxy is on: open a page in your browser, or try this in a terminal:"
        } else {
            "Send the traffic of this whole computer here, point one program at the proxy, or try this in a terminal:"
        };
        let actions = h_flex()
            .pt_1()
            .gap_2()
            .when(self.system_proxy_supported && !on, |el| {
                el.child(Button::new("empty-system").primary().small().icon(icon("plug")).label("Use as system proxy").on_click(cx.listener(|this, _, window, cx| this.toggle_system_proxy(window, cx))))
            })
            .when(self.trusted == Some(false), |el| {
                el.child(Button::new("empty-trust").outline().small().icon(icon("shield-check")).label("Trust the certificate…").on_click(cx.listener(|this, _, window, cx| this.open_setup(setup::Page::Certificate, window, cx))))
            })
            .child(Button::new("empty-phone").outline().small().icon(icon("smartphone")).label("Connect a phone…").on_click(cx.listener(|this, _, window, cx| this.open_setup(setup::Page::Devices, window, cx))));
        div().size_full().relative().child(empty("activity", "Waiting for traffic", text, p).child(
            h_flex()
                .gap_2()
                .pl_3()
                .pr_1()
                .h(px(32.))
                .rounded(px(8.))
                .bg(p.sunken)
                .border_1()
                .border_color(p.border)
                .child(mono().text_size(px(11.5)).child(cmd))
                .child(Button::new("copy-curl").ghost().xsmall().icon(icon("copy")).tooltip("Copy").on_click(cx.listener(move |this, _, window, cx| {
                    this.copy(copy.clone(), "Copied", window, cx);
                }))),
        ).child(actions))
    }

    fn render_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = pal(cx);
        let cols: Vec<&Column> = self.columns().collect();
        range
            .filter_map(|i| {
                let id = *self.flows.visible.get(i)?;
                let f = self.flows.get(id)?;
                let error = format::is_error(f);
                let selected = self.multi.contains(&id);
                let pinned = self.flows.ctx.pinned.contains(&id);
                let bg = if selected {
                    p.selected
                } else if error {
                    p.row_bad
                } else if pinned {
                    p.row_pin
                } else {
                    p.panel
                };
                Some(
                    h_flex()
                        .id(("row", id))
                        .role(Role::Row)
                        .aria_label(format!("{} {}", f.method, format::full_url(f)))
                        .aria_selected(selected)
                        .h(px(ROW))
                        .w_full()
                        .pl_2()
                        // the button for choosing columns is above this space
                        .pr(px(28.))
                        .relative()
                        .bg(bg)
                        .border_b_1()
                        .border_color(p.line)
                        .text_size(px(11.5))
                        .font_family(MONO_FONT)
                        .when(!selected, |el| el.hover(|s| s.bg(p.hover)))
                        .when(self.selected == Some(id), |el| el.child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(p.accent)))
                        .children(cols.iter().map(|c| render_cell(c, f, pinned, error, &p)))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                            this.focus.focus(window, cx);
                            if e.click_count == 2 {
                                if this.repeatable() == Some(id) {
                                    this.open_compose(Some(id), window, cx);
                                }
                            } else {
                                this.click_row(id, e.modifiers, window, cx);
                            }
                        }))
                        .on_mouse_down(MouseButton::Right, cx.listener(move |this, _, window, cx| {
                            this.focus.focus(window, cx);
                            this.menu_row = Some(id);
                            if !this.multi.contains(&id) {
                                this.follow = false;
                                this.select(id, window, cx);
                            }
                        }))
                        .into_any_element(),
                )
            })
            .collect()
    }
}

fn cell(c: &Column) -> Div {
    h_flex()
        .h_full()
        .px(px(6.))
        .overflow_hidden()
        .whitespace_nowrap()
        .map(|mut el| {
            if c.width > 0. {
                return el.w(px(c.width)).flex_none();
            }
            el = el.flex_1().min_w(px(80.));
            el.style().flex_grow = Some(if c.col == Col::Host { 0.8 } else { 1. });
            el
        })
        .when(c.right, |el| el.justify_end())
}

/// Marks for what WireCraft did to a request.
fn applied_icon(f: &FlowSummary) -> Option<&'static str> {
    let has = |n: &str| f.applied.iter().any(|a| a.starts_with(n));
    [("Breakpoint", "octagon-pause"), ("Map Local", "map-pin"), ("Map Remote", "route"), ("Script", "code-xml")]
        .into_iter()
        .find(|(n, _)| has(n))
        .map(|(_, i)| i)
        .or_else(|| (!f.applied.is_empty()).then_some("wand-sparkles"))
}

fn render_cell(c: &Column, f: &FlowSummary, pinned: bool, error: bool, p: &Pal) -> Div {
    let el = cell(c);
    match c.col {
        Col::Id => el
            .gap(px(3.))
            .text_color(p.text3)
            .when_some(applied_icon(f), |el, i| el.child(glyph(i, 11., p.warn)))
            .when(pinned, |el| el.child(glyph("pin", 11., p.accent_text)))
            .child(f.id.to_string()),
        Col::Tls => el.child(match (f.state == FlowState::Tunnel, f.tls) {
            (true, _) => glyph("lock", 11., p.warn),
            (_, true) => glyph("lock", 11., p.text3),
            _ => glyph("lock-open", 11., p.warn),
        }),
        Col::Method => el.font_weight(FontWeight::BOLD).text_color(p.method(&f.method)).child(f.method.clone()),
        Col::Status => match (f.state, f.status) {
            (FlowState::Paused, _) => el.child(pill("Paused", p.warn, p.warn_soft)),
            (_, Some(s)) => el.gap(px(6.)).text_color(p.status(Some(s))).when(s >= 400, |el| el.font_weight(FontWeight::BOLD)).child(dot(6., p.status(Some(s)))).child(s.to_string()),
            (FlowState::Error, _) => el.gap(px(6.)).text_color(p.bad).font_weight(FontWeight::BOLD).child(dot(6., p.bad)).child("ERR"),
            (FlowState::Tunnel, _) => el.text_color(p.text3).child("—"),
            _ => el.gap(px(6.)).text_color(p.text3).child(dot(6., p.info)).child("···"),
        },
        Col::Host => el.when(error, |el| el.text_color(p.bad)).child(div().truncate().child(f.host.clone())),
        Col::Path => {
            let path = if f.method == "CONNECT" { format!(":{}{}", f.port, f.note.as_ref().map(|n| format!("  ({n})")).unwrap_or_default()) } else { f.path.clone() };
            el.gap_2()
                .text_color(if error { p.bad } else { p.text2 })
                .child(div().truncate().child(path))
                .when(f.state == FlowState::Live, |el| el.child(pill("live", p.ok, p.ok_soft)))
                .when_some(f.error.clone(), |el, e| el.child(div().truncate().font_family(UI_FONT).text_size(px(11.)).opacity(0.85).child(e)))
        }
        Col::Type => el.font_family(UI_FONT).text_size(px(11.)).text_color(p.text3).child(f.kind.clone()),
        Col::Size => el.text_color(p.text2).child(if matches!(f.state, FlowState::Pending | FlowState::Tunnel) { "—".into() } else { format::bytes(f.resp_size) }),
        Col::Duration => el
            .text_color(if f.duration_ms.is_some_and(|d| d >= 1000.) { p.warn } else { p.text2 })
            .child(if f.state == FlowState::Live { "live".into() } else { format::duration(f.duration_ms) }),
        Col::Time => el.text_color(p.text3).child(format::clock(f.started)),
        Col::Client => el.font_family(UI_FONT).text_size(px(11.)).text_color(p.text2).child(div().truncate().child(f.client.clone().unwrap_or_else(|| "—".into()))),
    }
}

/// The menu of a row, also behind the inspector's "More" button.
pub(super) fn row_menu(menu: PopupMenu, ws: Entity<Workspace>, id: u64, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let this = ws.read(cx);
    let Some(f) = this.flows.get(id).cloned() else { return menu };
    let many: Vec<u64> = if this.multi.contains(&id) { this.multi.iter().copied().collect() } else { vec![id] };
    let n = many.len();
    let tunnel = f.method == "CONNECT";
    let pinned = this.flows.ctx.pinned.contains(&id);
    let favourite = this.engine.settings().favourites.contains(&f.host);

    type Run = Box<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>;
    let item = |name: &str, text: String, run: Run| {
        let ws = ws.clone();
        PopupMenuItem::new(text).icon(icon(name)).on_click(move |_, window, cx| ws.update(cx, |this, cx| run(this, window, cx)))
    };
    let host = f.host.clone();
    let h = |f: fn(&mut Workspace, &str, &mut Window, &mut Context<Workspace>)| -> Run {
        let host = host.clone();
        Box::new(move |this, window, cx| f(this, &host, window, cx))
    };
    let copy_ws = ws.clone();
    menu.label(if n > 1 { format!("{n} requests") } else { format!("{} {}", f.method, f.path.split('?').next().unwrap_or("")).chars().take(44).collect() })
        .item(item("pin", if pinned { "Unpin" } else { "Pin" }.into(), Box::new(move |t, _, cx| t.toggle_pin(id, cx))))
        .item(item("star", if favourite { "Remove host from favourites" } else { "Add host to favourites" }.into(), h(|t, h, _, cx| t.toggle_favourite(h, cx))))
        .separator()
        .item(item("link", if n > 1 { "Copy URLs" } else { "Copy URL" }.into(), Box::new(|t, w, cx| t.copy_urls(w, cx))))
        .when(!tunnel, |m| {
            m.submenu_with_icon(Some(icon("copy")), "Copy as", window, cx, move |mut m, _, _| {
                for (fmt, name) in copyas::FORMATS {
                    let ws = copy_ws.clone();
                    m = m.item(PopupMenuItem::new(name).on_click(move |_, window, cx| ws.update(cx, |t, cx| t.copy_as(id, fmt, window, cx))));
                }
                m
            })
        })
        .separator()
        .item(item("repeat", "Repeat".into(), Box::new(move |t, w, cx| t.replay(id, w, cx))).disabled(tunnel))
        .item(item("pencil", "Edit and repeat…".into(), Box::new(move |t, w, cx| t.open_compose(Some(id), w, cx))).disabled(tunnel))
        .item(item("file-diff", if n == 2 { "Compare the two".into() } else { "Compare (select two)".into() }, Box::new(|t, w, cx| t.compare(w, cx))).disabled(n != 2))
        .separator()
        .item(item("octagon-pause", "Breakpoint on this endpoint…".into(), Box::new(move |t, w, cx| t.rule_from(Kind::Breakpoints, id, w, cx))).disabled(tunnel))
        .item(item("map-pin", "Map local…".into(), Box::new(move |t, w, cx| t.rule_from(Kind::MapLocal, id, w, cx))).disabled(tunnel))
        .item(item("route", "Map remote…".into(), Box::new(move |t, w, cx| t.rule_from(Kind::MapRemote, id, w, cx))))
        .item(item("wand-sparkles", "Rewrite…".into(), Box::new(move |t, w, cx| t.rule_from(Kind::Rewrite, id, w, cx))))
        .item(item("code-xml", "Script…".into(), Box::new(move |t, w, cx| t.rule_from(Kind::Scripts, id, w, cx))))
        .item(item("ban", "Block this host".into(), h(|t, h, w, cx| t.block_host(h, w, cx))))
        .separator()
        .item(item("funnel", "Filter to this host".into(), h(|t, h, w, cx| t.set_query(&format!("host:{h}"), w, cx))))
        .item(item("lock-open", "Never decrypt this host".into(), h(|t, h, w, cx| t.never_decrypt(h, w, cx))).disabled(!f.tls))
        .separator()
        .item(item("download", if n > 1 { format!("Export {n} as HAR…") } else { "Export as HAR…".into() }, {
            let ids = many.clone();
            Box::new(move |t, w, cx| t.export_har(Some(ids.clone()), w, cx))
        }))
        .item(item("trash", if n > 1 { format!("Delete {n}") } else { "Delete".into() }, Box::new(move |t, w, cx| t.delete(many.clone(), w, cx))).danger())
}
