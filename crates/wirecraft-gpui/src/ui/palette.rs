//! One box to run any command or jump to a request.

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wirecraft_core::FlowSummary;

use super::chrome::keycap;
use super::rules::Kind;
use super::widgets::{glyph, mono};
use super::*;
use crate::theme::MONO_FONT;

type Run = Rc<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>;

struct Command {
    icon: &'static str,
    title: &'static str,
    keys: &'static str,
    run: Run,
}

#[derive(Clone)]
enum Item {
    /// Position in the list of commands.
    Command(usize),
    Flow(Box<FlowSummary>),
}

pub struct Palette {
    ws: Entity<Workspace>,
    input: Entity<InputState>,
    commands: Vec<Command>,
    items: Vec<Item>,
    at: usize,
    scroll: ScrollHandle,
}

fn commands(ws: &Workspace) -> Vec<Command> {
    let mut v: Vec<Command> = vec![];
    let mut add = |icon, title, keys, run: fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| v.push(Command { icon, title, keys, run: Rc::new(run) });
    add("circle-dot", if ws.engine.store.recording() { "Stop recording" } else { "Start recording" }, "secondary-r", |t, _, cx| t.toggle_recording(cx));
    add(if ws.flows.paused { "play" } else { "pause" }, if ws.flows.paused { "Resume the live table" } else { "Pause the live table" }, "space", |t, _, cx| t.toggle_live(cx));
    if ws.repeatable().is_some() {
        add("repeat", "Repeat the selected request", "r", |t, w, cx| t.replay_selected(w, cx));
        add("pencil", "Edit and repeat the selected request", "e", |t, w, cx| t.open_compose(t.repeatable(), w, cx));
        add("square-terminal", "Copy the selected request as cURL", "secondary-shift-c", |t, w, cx| {
            if let Some(id) = t.selected {
                t.copy_as(id, copyas::Format::Curl, w, cx);
            }
        });
    }
    if ws.selected.is_some() {
        add("pin", "Pin or unpin the selected request", "p", |t, _, cx| {
            if let Some(id) = t.selected {
                t.toggle_pin(id, cx);
            }
        });
    }
    if ws.multi.len() == 2 {
        add("file-diff", "Compare the two selected requests", "d", |t, w, cx| t.compare(w, cx));
    }
    if !ws.paused.is_empty() {
        add("play", "Continue everything held at breakpoints", "", |t, w, cx| t.resume_all(w, cx));
    }
    add("send", "Compose a request…", "", |t, w, cx| t.open_compose(None, w, cx));
    add("funnel", "Focus the filter", "secondary-l", |t, w, cx| t.filter.focus(w, cx));
    add("circle-alert", "Show only errors", "", |t, _, cx| {
        t.flows.chip = Chip::Errors;
        t.flows.refilter();
        cx.notify();
    });
    add("close", "Clear the filter", "escape", |t, w, cx| t.clear_filters(w, cx));
    add("trash", "Clear all requests", "secondary-shift-x", |t, w, cx| t.clear(w, cx));
    add("octagon-pause", "Breakpoints…", "", |t, w, cx| t.open_rules(Kind::Breakpoints, None, w, cx));
    add("map-pin", "Map local…", "", |t, w, cx| t.open_rules(Kind::MapLocal, None, w, cx));
    add("route", "Map remote…", "", |t, w, cx| t.open_rules(Kind::MapRemote, None, w, cx));
    add("wand-sparkles", "Rewrite rules…", "", |t, w, cx| t.open_rules(Kind::Rewrite, None, w, cx));
    add("code-xml", "Scripts…", "", |t, w, cx| t.open_rules(Kind::Scripts, None, w, cx));
    add("ban", "Blocked hosts…", "", |t, w, cx| t.open_rules(Kind::Block, None, w, cx));
    add("timer", "Throttle the network…", "", |t, w, cx| t.open_rules(Kind::Throttle, None, w, cx));
    add("upload", "Import a HAR or Charles session…", "secondary-o", |t, w, cx| t.import_dialog(w, cx));
    add("download", "Export everything as HAR…", "secondary-e", |t, w, cx| t.export_har(None, w, cx));
    add("panel-left", "Show or hide the sidebar", "secondary-b", |t, _, cx| {
        t.saved.sidebar = !t.saved.sidebar;
        cx.notify();
    });
    add("sun-moon", "Theme: follow the system", "", |t, _, cx| t.set_theme("system", cx));
    add("moon", "Theme: dark", "", |t, _, cx| t.set_theme("dark", cx));
    add("sun", "Theme: light", "", |t, _, cx| t.set_theme("light", cx));
    add("plug", "Turn the system proxy on or off", "", |t, w, cx| t.toggle_system_proxy(w, cx));
    add("shield-check", "Root certificate…", "", |t, w, cx| t.open_setup(setup::Page::Certificate, w, cx));
    add("smartphone", "Connect a phone…", "", |t, w, cx| t.open_setup(setup::Page::Devices, w, cx));
    add("braces", "Protobuf definitions (.proto)…", "", |t, w, cx| t.open_setup(setup::Page::Protobuf, w, cx));
    add("settings", "Settings…", "secondary-,", |t, w, cx| t.open_setup(setup::Page::General, w, cx));
    add("download", "Check for updates", "", |t, w, cx| {
        t.check_update(true, w, cx);
        t.open_setup(setup::Page::Updates, w, cx);
    });
    add("folder-open", "Open the logs folder", "", |_, _, cx| cx.open_with_system(&engine::logs_dir()));
    add("keyboard", "Keyboard shortcuts", "?", |t, w, cx| t.show(Overlay::Shortcuts, w, cx));
    v
}

/// Every word has to appear; the earlier the first one does, the better.
fn score(title: &str, words: &[String]) -> Option<usize> {
    let t = title.to_lowercase();
    let first = words.first().map_or(Some(0), |w| t.find(w.as_str()))?;
    words.iter().all(|w| t.contains(w.as_str())).then_some(first)
}

impl Palette {
    pub fn new(ws: Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type a command, a host or a path…"));
        input.update(cx, |i, cx| i.focus(window, cx));
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => this.search(cx),
            InputEvent::PressEnter { .. } => this.run(this.at, window, cx),
            _ => {}
        })
        .detach();
        let mut this = Self { ws: ws.clone(), input, commands: vec![], items: vec![], at: 0, scroll: ScrollHandle::new() };
        // the workspace is being updated while it opens this
        cx.defer_in(window, move |this, _, cx| {
            this.commands = commands(ws.read(cx));
            this.search(cx);
        });
        this.at = 0;
        this
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        let words: Vec<String> = self.input.read(cx).value().to_lowercase().split_whitespace().map(Into::into).collect();
        let mut hits: Vec<_> = self.commands.iter().enumerate().filter_map(|(i, c)| Some((score(c.title, &words)?, i))).collect();
        hits.sort();
        self.items = hits.into_iter().map(|(_, i)| Item::Command(i)).collect();
        if !words.is_empty() {
            let flows = &self.ws.read(cx).flows;
            let found = flows.visible.iter().rev().filter_map(|id| flows.get(*id)).filter(|f| score(&format!("{} {}", f.method, format::full_url(f)), &words).is_some()).take(30);
            self.items.extend(found.map(|f| Item::Flow(Box::new(f.clone()))));
        }
        self.at = 0;
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let n = self.items.len() as isize;
        if n > 0 {
            self.at = (self.at as isize + by).rem_euclid(n) as usize;
            self.scroll.scroll_to_item(self.at);
            cx.notify();
        }
    }

    fn run(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.items.get(i).cloned() else { return };
        let run: Run = match item {
            Item::Command(i) => self.commands[i].run.clone(),
            Item::Flow(f) => Rc::new(move |t, window, cx| t.jump_to(f.id, window, cx)),
        };
        let ws = self.ws.clone();
        window.defer(cx, move |window, cx| {
            ws.update(cx, |ws, cx| {
                ws.close_overlay(window, cx);
                run(ws, window, cx);
            })
        });
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let rows = self.items.iter().enumerate().map(|(i, item)| {
            let row = h_flex().id(("item", i)).h(px(34.)).flex_none().mx_2().px_3().gap_3().rounded(px(6.)).cursor_pointer();
            let row = row.when(i == self.at, |el| el.bg(p.selected)).when(i != self.at, |el| el.hover(|s| s.bg(p.hover)));
            match item {
                Item::Command(c) => {
                    let c = &self.commands[*c];
                    row.child(glyph(c.icon, 15., p.text2)).child(div().flex_1().child(c.title)).when(!c.keys.is_empty(), |el| el.child(keycap(c.keys, &p)))
                }
                Item::Flow(f) => row
                    .child(div().w(px(15.)).flex_none().child(glyph("arrow-right", 13., p.text3)))
                    .child(mono().w(px(52.)).flex_none().text_size(px(11.)).text_color(p.method(&f.method)).child(f.method.clone()))
                    .child(mono().flex_1().min_w_0().truncate().text_size(px(11.5)).child(format::full_url(f)))
                    .child(mono().flex_none().text_size(px(11.)).text_color(p.status(f.status)).child(f.status.map_or_else(|| "—".into(), |s| s.to_string()))),
            }
            .on_click(cx.listener(move |this, _, window, cx| this.run(i, window, cx)))
        });
        v_flex()
            .id("palette")
            .occlude()
            .w(px(640.))
            .max_w(relative(0.92))
            .overflow_hidden()
            .bg(p.overlay)
            .border_1()
            .border_color(p.border)
            .rounded(px(12.))
            .shadow_xl()
            .on_click(|_, _, cx| cx.stop_propagation())
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.step(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.step(1, cx);
                cx.stop_propagation();
            }))
            .child(h_flex().h(px(50.)).px_4().gap_2().border_b_1().border_color(p.line).child(glyph("search", 16., p.text3)).child(Input::new(&self.input).appearance(false).text_size(px(15.))))
            .child(
                v_flex()
                    .id("items")
                    .max_h(px(400.))
                    .py_2()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows)
                    .when(self.items.is_empty(), |el| el.child(div().px_5().py_3().text_color(p.text3).child("Nothing matches"))),
            )
            .child(
                h_flex()
                    .h(px(30.))
                    .px_4()
                    .gap_4()
                    .border_t_1()
                    .border_color(p.line)
                    .bg(p.raised)
                    .font_family(MONO_FONT)
                    .text_size(px(10.5))
                    .text_color(p.text3)
                    .child("↑↓ choose")
                    .child("↵ run")
                    .child("esc close"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the one of GPUI would hide it
    use core::prelude::v1::test;

    #[test]
    fn words_match_in_any_order_and_early_ones_first() {
        let w = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(score("Theme: dark", &w("dark theme")), Some(7));
        assert_eq!(score("Theme: dark", &w("light")), None);
        assert_eq!(score("Anything", &[]), Some(0));
        assert!(score("Copy URL", &w("copy")) < score("Full copy", &w("copy")));
    }
}
