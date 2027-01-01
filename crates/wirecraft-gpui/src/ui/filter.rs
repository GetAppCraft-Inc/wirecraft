//! The filter field with its autocomplete, and the type buttons under it.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, IndentInline, Input, InputEvent, InputState, MoveDown, MoveUp, Position};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::model::CHIPS;
use super::widgets::{glyph, icon_button, mono};
use super::*;
use crate::theme::Pal;
use crate::query::{self, Completion};

#[derive(Clone)]
pub struct Suggestion {
    insert: String,
    detail: String,
    count: Option<usize>,
}

pub struct Filter {
    pub input: Entity<InputState>,
    suggestions: Vec<Suggestion>,
    picked: usize,
    pub counts: [usize; CHIPS.len()],
    /// Cancels the previous search when the text changes again.
    body_search: Option<Task<()>>,
    searching: bool,
}

impl Filter {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Filter: words in the URL, or status:5xx  host:*.api.com  method:POST  body:\"timeout\"  -type:img  size:>10kb"));
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => this.on_filter_change(window, cx),
            InputEvent::Blur => {
                this.filter.suggestions.clear();
                this.remember_filter();
                cx.notify();
            }
            _ => {}
        })
        .detach();
        Self { input, suggestions: vec![], picked: 0, counts: Default::default(), body_search: None, searching: false }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.input.update(cx, |i, cx| i.focus(window, cx));
    }
}

impl Workspace {
    pub fn set_query(&mut self, q: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.filter.input.update(cx, |i, cx| i.set_value(q.to_string(), window, cx));
        self.apply_query(q, window, cx);
        self.filter.suggestions.clear();
    }

    fn apply_query(&mut self, q: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.flows.set_query(q);
        self.search_bodies(window, cx);
        cx.notify();
    }

    fn on_filter_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (q, caret) = self.filter.input.read_with(cx, |i, _| (i.value(), i.cursor()));
        self.apply_query(&q, window, cx);
        let c = query::completion_at(&q, caret);
        self.filter.suggestions = self.suggest(&c);
        self.filter.picked = 0;
    }

    /// `body:` terms need every body decoded: done in the background, a moment after the typing stops.
    fn search_bodies(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted: Vec<String> = query::body_needles(self.flows.terms());
        self.flows.ctx.body_hits.retain(|k, _| wanted.contains(k));
        self.filter.searching = !wanted.is_empty();
        if wanted.is_empty() {
            self.filter.body_search = None;
            return;
        }
        let engine = self.engine.clone();
        self.filter.body_search = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let hits = cx
                .background_spawn(async move { wanted.into_iter().map(|n| (engine.search_bodies(&n).into_iter().collect(), n)).map(|(h, n)| (n, h)).collect() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.flows.ctx.body_hits = hits;
                this.flows.refilter();
                this.filter.searching = false;
                cx.notify();
            });
        }));
    }

    fn suggest(&self, c: &Completion) -> Vec<Suggestion> {
        let p = c.prefix.to_lowercase();
        let Some(key) = c.key else {
            if p.is_empty() {
                return vec![];
            }
            return query::KEY_HELP
                .iter()
                .filter(|(k, ..)| k.starts_with(&p))
                .map(|(k, help, _)| Suggestion { insert: format!("{k}:"), detail: help.to_string(), count: None })
                .collect();
        };
        let examples = query::KEY_HELP.iter().find(|(k, ..)| *k == key).map_or(&[][..], |k| k.2);
        let detail = |v: &str| examples.iter().find(|(e, _)| e.eq_ignore_ascii_case(v)).map_or("", |e| e.1).to_string();
        let mut out: Vec<Suggestion> = if matches!(key, "status" | "host" | "client" | "method" | "type") {
            // what was really captured, most frequent first
            let mut n: HashMap<String, usize> = HashMap::new();
            for f in self.flows.iter() {
                match key {
                    "status" => match f.status {
                        Some(s) => {
                            *n.entry(s.to_string()).or_default() += 1;
                            *n.entry(format!("{}xx", s / 100)).or_default() += 1;
                        }
                        None => *n.entry("pending".into()).or_default() += 1,
                    },
                    "host" => *n.entry(f.host.clone()).or_default() += 1,
                    "client" => *n.entry(f.client.clone().unwrap_or_default()).or_default() += 1,
                    "method" => *n.entry(f.method.clone()).or_default() += 1,
                    _ => *n.entry(f.kind.to_lowercase()).or_default() += 1,
                }
            }
            n.retain(|k, _| !k.is_empty());
            let mut v: Vec<_> = n.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            v.into_iter()
                .map(|(k, n)| {
                    let text = k.parse::<u16>().map(|s| format::status_text(s).to_string()).unwrap_or_else(|_| detail(&k));
                    Suggestion { detail: text, insert: if k.contains(' ') { format!("\"{k}\"") } else { k }, count: Some(n) }
                })
                .collect()
        } else {
            examples.iter().map(|(v, d)| Suggestion { insert: v.to_string(), detail: d.to_string(), count: None }).collect()
        };
        out.retain(|s| s.insert.to_lowercase().contains(&p) && !s.insert.eq_ignore_ascii_case(&p));
        out.truncate(9);
        out
    }

    fn complete(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.filter.suggestions.get(i).cloned() else { return };
        let (q, caret) = self.filter.input.read_with(cx, |i, _| (i.value().to_string(), i.cursor()));
        let c = query::completion_at(&q, caret);
        let word = &q[c.start..c.end];
        let neg = if word.starts_with(['-', '!']) { &word[..1] } else { "" };
        let key = if c.key.is_some() { word[neg.len()..].split_once(':').map_or("", |w| w.0) } else { "" };
        let mut head = format!("{}{neg}{key}{}{}", &q[..c.start], if key.is_empty() { "" } else { ":" }, s.insert);
        if !s.insert.ends_with(':') {
            head.push(' ');
        }
        let text = format!("{head}{}", q[c.end..].trim_start());
        self.filter.input.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            i.set_cursor_position(Position::new(0, head.encode_utf16().count() as u32), window, cx);
        });
        self.on_filter_change(window, cx);
    }

    fn remember_filter(&mut self) {
        // only filters that were finished, not every step of typing them
        let q = self.filter_text();
        if q.len() > 2 {
            let r = &mut self.saved.recent_filters;
            r.retain(|x| *x != q);
            r.insert(0, q);
            r.truncate(12);
        }
    }

    fn filter_text(&self) -> String {
        self.flows.terms().iter().map(query::Term::to_query).collect::<Vec<_>>().join(" ")
    }

    pub(super) fn render_filter_bar(&mut self, width: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let ws = cx.entity();
        let q = self.filter_text();
        let saved = self.saved.saved_filters.contains(&q);
        let focused = self.filter.input.focus_handle(cx).is_focused(window);
        let open = focused && !self.filter.suggestions.is_empty();
        let shown = self.flows.visible.len();
        let menu = {
            let ws = ws.clone();
            move |mut menu: gpui_kit::component::menu::PopupMenu, _: &mut Window, cx: &mut Context<gpui_kit::component::menu::PopupMenu>| {
                let s = ws.read(cx).saved.clone();
                for (title, name, list) in [("Saved", "star", &s.saved_filters), ("Recent", "clock", &s.recent_filters)] {
                    if list.is_empty() {
                        continue;
                    }
                    menu = menu.label(title);
                    for q in list {
                        let (ws, text) = (ws.clone(), q.clone());
                        menu = menu.item(
                            PopupMenuItem::new(q.clone()).icon(crate::assets::icon(name)).on_click(move |_, window, cx| ws.update(cx, |t, cx| t.set_query(&text, window, cx))),
                        );
                    }
                }
                if s.saved_filters.is_empty() && s.recent_filters.is_empty() { menu.label("Filters you use appear here") } else { menu }
            }
        };
        let field = div()
            .flex_1()
            .min_w_0()
            .relative()
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.pick_suggestion(1, cx)))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.pick_suggestion(-1, cx)))
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                if !this.filter.suggestions.is_empty() {
                    this.complete(this.filter.picked, window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                // Enter on a half-typed word completes it; otherwise it moves on to the results
                if this.filter.suggestions.is_empty() {
                    this.remember_filter();
                    this.focus.clone().focus(window, cx);
                } else {
                    this.complete(this.filter.picked, window, cx);
                }
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if !this.filter.suggestions.is_empty() {
                    this.filter.suggestions.clear();
                } else if !this.filter.input.read(cx).value().is_empty() {
                    this.set_query("", window, cx);
                } else {
                    this.focus.clone().focus(window, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
                Input::new(&self.filter.input)
                    .h(px(28.))
                    .text_size(px(12.))
                    .font_family(crate::theme::MONO_FONT)
                    .prefix(glyph("funnel", 13., p.text3))
                    .suffix(h_flex().gap_1().when(self.filter.searching, |el| el.child(div().text_size(px(11.)).text_color(p.text3).child("searching bodies…"))))
                    .cleanable(true),
            )
            .when(open, |el| el.child(self.render_suggestions(&p, cx)));

        // in a narrow window only the types that were seen
        let roomy = width >= 1120.;
        let chips = CHIPS.iter().enumerate().filter(|(i, (chip, _))| roomy || self.filter.counts[*i] > 0 || [Chip::All, Chip::Errors, self.flows.chip].contains(chip)).map(|(i, (chip, name))| {
            let on = self.flows.chip == *chip;
            let n = self.filter.counts[i];
            let error = *chip == Chip::Errors && n > 0;
            h_flex()
                .id(("chip", i))
                .role(Role::RadioButton)
                .aria_label(*name)
                .aria_selected(on)
                .h(px(22.))
                .px_2()
                .gap(px(5.))
                .rounded(px(5.))
                .cursor_pointer()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .bg(if on { p.accent_soft } else { transparent_black() })
                .text_color(if on {
                    p.accent_text
                } else if error {
                    p.bad
                } else {
                    p.text2
                })
                .hover(|s| s.bg(if on { p.accent_soft } else { p.hover }))
                .child(*name)
                .when(n > 0 && *chip != Chip::All, |el| el.child(div().text_size(px(10.5)).opacity(0.7).child(format::count(n))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.flows.chip = if this.flows.chip == *chip { Chip::All } else { *chip };
                    this.flows.refilter();
                    cx.notify();
                }))
        });
        h_flex()
            .h(px(40.))
            .flex_none()
            .w_full()
            .px_2()
            .gap_2()
            .bg(p.panel)
            .border_b_1()
            .border_color(p.border)
            .child(field)
            .child(
                icon_button("save-filter", if saved { "star-fill" } else { "star" }, if saved { "Remove from saved filters" } else { "Save this filter" })
                    .disabled_if(q.is_empty())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let s = &mut this.saved.saved_filters;
                        if s.contains(&q) { s.retain(|x| *x != q) } else { s.insert(0, q.clone()) }
                        cx.notify();
                    })),
            )
            .child(icon_button("filters", "clock", "Saved and recent filters").dropdown_menu_with_anchor(Anchor::TopRight, menu))
            .child(h_flex().gap(px(2.)).children(chips))
            .when(self.flows.filtered(), |el| {
                el.child(mono().flex_none().text_size(px(11.)).text_color(p.text2).child(format!("{} / {}", format::int(shown), format::int(self.flows.len()))))
                    .child(Button::new("reset").ghost().xsmall().label("Clear").on_click(cx.listener(|this, _, window, cx| this.clear_filters(window, cx))))
            })
            .into_any_element()
    }

    fn pick_suggestion(&mut self, by: isize, cx: &mut Context<Self>) {
        let n = self.filter.suggestions.len() as isize;
        if n > 0 {
            self.filter.picked = (self.filter.picked as isize + by).rem_euclid(n) as usize;
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn render_suggestions(&self, p: &Pal, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = self.filter.suggestions.iter().enumerate().map(|(i, s)| {
            h_flex()
                .id(("suggestion", i))
                .h(px(26.))
                .px_2()
                .gap_3()
                .rounded(px(5.))
                .cursor_pointer()
                .when(i == self.filter.picked, |el| el.bg(p.selected))
                .hover(|s| s.bg(p.hover))
                .child(mono().text_size(px(12.)).text_color(p.accent_text).child(s.insert.clone()))
                .child(div().flex_1().truncate().text_size(px(11.5)).text_color(p.text2).child(s.detail.clone()))
                .when_some(s.count, |el, n| el.child(div().text_size(px(11.)).text_color(p.text3).child(format::int(n))))
                // the press would take the focus from the field, and that closes the list
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.complete(i, window, cx);
                    this.filter.focus(window, cx);
                }))
        });
        deferred(
            v_flex()
                .occlude()
                .absolute()
                .top(px(30.))
                .left(px(20.))
                .w(px(440.))
                .p_1()
                .bg(p.overlay)
                .border_1()
                .border_color(p.border)
                .rounded(px(8.))
                .shadow_lg()
                .children(rows)
                .child(div().px_2().pt_1().text_size(px(10.5)).text_color(p.text3).child("↑ ↓ to choose · Tab or Enter to insert · -key: excludes")),
        )
        .with_priority(1)
    }
}

pub trait DisabledIf {
    fn disabled_if(self, d: bool) -> Self;
}

impl DisabledIf for Button {
    fn disabled_if(self, d: bool) -> Self {
        gpui_kit::component::Disableable::disabled(self, d)
    }
}
