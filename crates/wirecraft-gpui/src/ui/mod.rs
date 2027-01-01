//! The main window.

mod chrome;
mod compose;
mod diff_view;
mod filter;
mod inspector;
pub mod model;
mod palette;
mod rules;
mod setup;
mod sidebar;
mod table;
mod widgets;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Sizable as _, TitleBar, WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wirecraft_backend::sysproxy;
use wirecraft_core::{Flow, FlowState, Paused};

use crate::copyas;
use crate::engine::{self, Engine, Feed, ProxyStatus, R, Session};
use crate::format;
use crate::instance::Instance;
use crate::theme::{self, UI_FONT, pal};
use crate::ui_state::UiState;
use crate::updater;
use model::{Chip, Flows, Group, Grouping, Source};
use rules::Kind;
use widgets::{bad, info, job, notify, ok};

actions!(
    wirecraft,
    [
        ToggleRecording,
        ToggleLive,
        ClearAll,
        FocusFilter,
        OpenPalette,
        SelectNext,
        SelectPrev,
        PageDown,
        PageUp,
        SelectFirst,
        FollowEnd,
        ExtendNext,
        ExtendPrev,
        SelectAll,
        RepeatSelected,
        PinSelected,
        EditSelected,
        BreakSelected,
        CompareSelected,
        CopyCurl,
        CopyUrl,
        DeleteSelected,
        ExportHar,
        ImportHar,
        ToggleSidebar,
        ShowShortcuts,
        OpenSettings,
        CloseOverlay,
        Quit
    ]
);

/// Shown by the shortcuts panel; `secondary` is Cmd on macOS and Ctrl elsewhere.
pub const SHORTCUTS: &[(&str, &str)] = &[
    ("secondary-k", "Search or run a command"),
    ("secondary-l", "Focus the filter"),
    ("secondary-r", "Start / stop recording"),
    ("space", "Pause / resume the live table"),
    ("up / down", "Previous / next request"),
    ("home / end", "First request / follow new traffic"),
    ("r", "Repeat the selected request"),
    ("e", "Edit and repeat"),
    ("p", "Pin / unpin"),
    ("b", "Breakpoint on this endpoint"),
    ("d", "Compare the two selected requests"),
    ("secondary-c", "Copy URL"),
    ("secondary-shift-c", "Copy as cURL"),
    ("delete", "Delete selected"),
    ("secondary-shift-x", "Clear all"),
    ("secondary-o", "Import HAR or Charles session"),
    ("secondary-e", "Export as HAR"),
    ("secondary-b", "Toggle sidebar"),
    ("secondary-,", "Setup & settings"),
    ("escape", "Close, or clear the filter"),
    ("?", "Show shortcuts"),
];

/// A key together with Cmd on macOS and Ctrl elsewhere.
macro_rules! cmd {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

pub fn init(cx: &mut App) {
    // single letters only while the table has the focus, so that they can be typed everywhere else
    let table = Some("Flows");
    let any = Some("Workspace");
    cx.bind_keys([
        KeyBinding::new(cmd!("r"), ToggleRecording, any),
        KeyBinding::new(cmd!("shift-x"), ClearAll, any),
        KeyBinding::new(cmd!("l"), FocusFilter, any),
        KeyBinding::new(cmd!("k"), OpenPalette, any),
        KeyBinding::new(cmd!("e"), ExportHar, any),
        KeyBinding::new(cmd!("o"), ImportHar, any),
        KeyBinding::new(cmd!("b"), ToggleSidebar, any),
        KeyBinding::new(cmd!(","), OpenSettings, any),
        KeyBinding::new("escape", CloseOverlay, any),
        KeyBinding::new(cmd!("q"), Quit, None),
        KeyBinding::new(cmd!("shift-c"), CopyCurl, table),
        KeyBinding::new(cmd!("c"), CopyUrl, table),
        KeyBinding::new(cmd!("a"), SelectAll, table),
        KeyBinding::new("space", ToggleLive, table),
        KeyBinding::new("down", SelectNext, table),
        KeyBinding::new("up", SelectPrev, table),
        KeyBinding::new("shift-down", ExtendNext, table),
        KeyBinding::new("shift-up", ExtendPrev, table),
        KeyBinding::new("pagedown", PageDown, table),
        KeyBinding::new("pageup", PageUp, table),
        KeyBinding::new("home", SelectFirst, table),
        KeyBinding::new("end", FollowEnd, table),
        KeyBinding::new("r", RepeatSelected, table),
        KeyBinding::new("p", PinSelected, table),
        KeyBinding::new("e", EditSelected, table),
        KeyBinding::new("b", BreakSelected, table),
        KeyBinding::new("d", CompareSelected, table),
        KeyBinding::new("delete", DeleteSelected, table),
        KeyBinding::new("backspace", DeleteSelected, table),
        KeyBinding::new("?", ShowShortcuts, table),
        KeyBinding::new("shift-/", ShowShortcuts, table),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
}

pub fn open(engine: Arc<Engine>, mut instance: Instance, cx: &mut App) -> Task<Result<()>> {
    let saved = UiState::load();
    let fits = |b: &Bounds<Pixels>, cx: &App| cx.displays().iter().any(|d| d.bounds().contains(&(b.origin + point(px(80.), px(20.)))));
    let bounds = saved
        .window
        .map(|[x, y, w, h]| Bounds::new(point(px(x), px(y)), size(px(w), px(h))))
        .filter(|b| fits(b, cx))
        .unwrap_or_else(|| {
            let screen = cx.primary_display().map_or(size(px(1440.), px(900.)), |d| d.bounds().size);
            Bounds::centered(None, size(px(1440.).min(screen.width * 0.94), px(900.).min(screen.height * 0.88)), cx)
        });
    let options = WindowOptions {
        window_bounds: Some(if saved.maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
        window_min_size: Some(size(px(860.), px(520.))),
        app_id: Some("dev.wirecraft.app".into()),
        ..TitleBar::window_options()
    };
    let quit = engine.quit_signal();
    let opened = gpui_kit::open_window(options, cx, {
        let engine = engine.clone();
        move |window, cx| {
            window.set_window_title("WireCraft");
            cx.new(|cx| Workspace::new(engine, saved, window, cx))
        }
    });
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let (window, view) = opened.await?;
        cx.update(|cx| {
            cx.on_app_quit(move |cx| {
                view.read(cx).saved.save();
                engine.restore_system_proxy();
                tracing::info!("WireCraft quit");
                async {}
            })
            .detach();
            cx.activate(true);
            cx.spawn(async move |cx| {
                if quit.await.is_ok() {
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                while instance.shown.next().await.is_some() {
                    let _ = window.update(cx, |_, window, cx| {
                        window.activate_window();
                        cx.activate(true);
                    });
                }
            })
            .detach();
        });
        Ok(())
    })
}

/// What is open on top of the table.
pub enum Overlay {
    Rules(Entity<rules::RulesPanel>),
    Compose(Entity<compose::Compose>),
    Diff(Entity<diff_view::DiffView>),
    Setup(Entity<setup::Setup>),
    Palette(Entity<palette::Palette>),
    Shortcuts,
}

pub struct Workspace {
    pub engine: Arc<Engine>,
    pub focus: FocusHandle,
    pub saved: UiState,
    pub flows: Flows,
    pub selected: Option<u64>,
    /// Everything that is selected, including `selected`.
    pub multi: BTreeSet<u64>,
    anchor: Option<u64>,
    pub scroll: UniformListScrollHandle,
    /// Keep the newest request in view.
    pub follow: bool,
    pub menu_row: Option<u64>,
    /// How wide the table is.
    room: f32,
    /// Too narrow for the inspector beside the table.
    cramped: bool,
    pub inspector: inspector::Inspector,
    pub filter: filter::Filter,
    pub overlay: Option<Overlay>,
    overlay_return: Option<FocusHandle>,
    /// Holds the focus while a panel is open, so that Esc and the shortcuts keep working in it.
    overlay_focus: FocusHandle,
    pub status: ProxyStatus,
    /// Whether the system trusts the root certificate; `None` until that is known.
    pub trusted: Option<bool>,
    /// Whether WireCraft can switch the proxy of this system.
    pub system_proxy_supported: bool,
    pub paused: Vec<Paused>,
    pub rate: f32,
    last_total: u64,
    pub bytes: u64,
    // sidebar
    pub grouping: Grouping,
    pub groups: Vec<Group>,
    pub expanded: std::collections::HashMap<String, bool>,
    pub find: Entity<InputState>,
    pub session_name: Option<Entity<InputState>>,
    pub sessions: Vec<Session>,
    pub update: updater::State,
}

impl Workspace {
    fn new(engine: Arc<Engine>, saved: UiState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find source…"));
        cx.subscribe(&find, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.count(cx);
            }
        })
        .detach();
        cx.observe_window_bounds(window, |this, window, _| {
            this.saved.maximized = window.is_maximized();
            if let WindowBounds::Windowed(b) = window.window_bounds() {
                this.saved.window = Some([b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from));
            }
        })
        .detach();
        cx.observe_window_appearance(window, |this, _, cx| {
            let theme = this.engine.settings().theme;
            if theme == "system" {
                theme::apply(&theme, cx);
            }
        })
        .detach();

        let mut flows = Flows::default();
        let mut feed = engine.feed();
        flows.reset(engine.store.summaries());
        cx.spawn_in(window, async move |this, cx| {
            while let Some(f) = feed.next().await {
                if this.update_in(cx, |this, window, cx| this.on_feed(f, window, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update_in(cx, |this, window, cx| this.on_second(window, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();

        // what had the focus is gone, for example a field of a deleted rule
        cx.on_focus_lost(window, |this, window, cx| {
            let to = if this.overlay.is_some() { &this.overlay_focus } else { &this.focus };
            to.clone().focus(window, cx);
        })
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let status = engine.status();
        let onboarded = engine.settings().onboarded;
        let mut this = Self {
            inspector: inspector::Inspector::new(window, cx),
            filter: filter::Filter::new(window, cx),
            engine,
            focus,
            saved,
            flows,
            selected: None,
            multi: BTreeSet::new(),
            anchor: None,
            scroll: UniformListScrollHandle::new(),
            follow: true,
            menu_row: None,
            room: 0.,
            cramped: false,
            overlay: None,
            overlay_return: None,
            overlay_focus: cx.focus_handle(),
            status,
            trusted: None,
            system_proxy_supported: false,
            paused: vec![],
            rate: 0.,
            last_total: 0,
            bytes: 0,
            grouping: Grouping::App,
            groups: vec![],
            expanded: Default::default(),
            find,
            session_name: None,
            sessions: vec![],
            update: updater::State::Idle,
        };
        this.refresh_trust(window, cx);
        this.refresh_sessions(window, cx);
        this.start_updates(window, cx);
        if !this.engine.settings().proto_paths.is_empty() {
            this.load_schemas(window, cx);
        }
        if let Some(e) = this.status.error.clone() {
            cx.defer_in(window, move |_, window, cx| {
                window.push_notification(bad(e.into()).title("The proxy didn't start").autohide(false), cx);
            });
        }
        if !onboarded {
            cx.defer_in(window, |this, window, cx| this.open_setup(setup::Page::Welcome, window, cx));
        }
        this
    }

    // ------------------------------------------------------------ live data

    fn on_feed(&mut self, f: Feed, window: &mut Window, cx: &mut Context<Self>) {
        let at_end = self.scroll.is_scrolled_to_end().unwrap_or(true);
        let mut reload = false;
        let mut removed = false;
        match f {
            Feed::Resync => {
                self.flows.reset(self.engine.store.summaries());
                reload = true;
            }
            Feed::Events(ev) => {
                use wirecraft_core::StoreEvent::*;
                for e in &ev {
                    match e {
                        Upsert { flow } => {
                            reload |= Some(flow.id) == self.selected;
                            // breakpoints announce themselves through the flow they stopped
                            if flow.state == FlowState::Paused || !self.paused.is_empty() {
                                self.paused = self.engine.breaks.list();
                            }
                        }
                        Removed { .. } | Cleared => removed = true,
                    }
                }
                self.flows.apply(ev);
                self.flows.settle();
            }
        }
        if removed {
            self.bytes = self.engine.store.stats().1;
            self.count(cx);
        }
        if reload || removed {
            let flows = &self.flows;
            self.multi.retain(|id| flows.get(*id).is_some());
            self.selected = self.selected.filter(|id| flows.get(*id).is_some());
            self.load_detail(window, cx);
        }
        if self.follow && at_end && !self.flows.paused && self.flows.sort == (model::Col::Id, false) {
            self.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    fn on_second(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let total = self.engine.requests_total();
        let rate = total.saturating_sub(self.last_total) as f32;
        let bytes = self.engine.store.stats().1;
        let paused = self.engine.breaks.list();
        let changed = rate != self.rate || bytes != self.bytes || paused.len() != self.paused.len();
        self.last_total = total;
        self.rate = rate;
        self.bytes = bytes;
        self.paused = paused;
        self.sync_paused(window, cx);
        if self.flows.settle() || changed {
            cx.notify();
        }
        if self.flows.uncounted {
            self.count(cx);
        }
    }

    /// Recount the sidebar and the type buttons.
    pub fn count(&mut self, cx: &mut Context<Self>) {
        self.flows.uncounted = false;
        self.groups = self.flows.groups(self.grouping, &self.find.read(cx).value());
        self.filter.counts = self.flows.chip_counts();
        cx.notify();
    }

    pub fn refresh_trust(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        job(&self.engine.clone(), window, cx, |e| (e.trust_status(), sysproxy::status(e.settings().port)), |this, (t, system), _, cx| {
            this.trusted = t.iter().find(|t| t.id == "system").map(|t| t.state == "trusted");
            this.system_proxy_supported = system.supported;
            cx.notify();
        });
    }

    /// Read the .proto files again, and show the selected request with them.
    pub fn load_schemas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        job(&self.engine.clone(), window, cx, |e| e.load_schemas(), |this, _, window, cx| {
            this.load_detail(window, cx);
            cx.notify();
        });
    }

    pub fn refresh_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        job(&self.engine.clone(), window, cx, |_| engine::sessions(), |this, s, _, cx| {
            this.sessions = s;
            cx.notify();
        });
    }

    // ------------------------------------------------------------ selection

    pub fn select(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.multi = BTreeSet::from([id]);
        self.anchor = Some(id);
        self.set_current(Some(id), window, cx);
    }

    fn set_current(&mut self, id: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = id;
        self.load_detail(window, cx);
        cx.notify();
    }

    pub fn click_row(&mut self, id: u64, m: Modifiers, window: &mut Window, cx: &mut Context<Self>) {
        self.follow = false;
        if m.shift {
            self.extend_to(id, window, cx);
        } else if m.secondary(cx) {
            if !self.multi.remove(&id) {
                self.multi.insert(id);
            }
            self.anchor = Some(id);
            let current = if self.multi.contains(&id) { Some(id) } else { self.multi.last().copied() };
            self.set_current(current, window, cx);
        } else {
            self.select(id, window, cx);
        }
    }

    fn extend_to(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(a), Some(b)) = (self.anchor.and_then(|a| self.flows.position(a)), self.flows.position(id)) else {
            return self.select(id, window, cx);
        };
        self.multi = self.flows.visible[a.min(b)..=a.max(b)].iter().copied().collect();
        self.set_current(Some(id), window, cx);
    }

    fn step(&mut self, by: isize, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.flows.visible.len() as isize;
        if n == 0 {
            return;
        }
        let i = match self.selected.and_then(|id| self.flows.position(id)) {
            Some(i) => (i as isize + by).clamp(0, n - 1),
            None if by > 0 => 0,
            None => n - 1,
        } as usize;
        let id = self.flows.visible[i];
        self.follow = false;
        if extend { self.extend_to(id, window, cx) } else { self.select(id, window, cx) }
        self.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
    }

    pub fn follow_end(&mut self, cx: &mut Context<Self>) {
        self.follow = true;
        if self.flows.paused {
            self.flows.paused = false;
            self.flows.refilter();
        }
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// The selected flow, when it can be sent again.
    fn repeatable(&self) -> Option<u64> {
        self.selected.filter(|id| self.flows.get(*id).is_some_and(|f| f.method != "CONNECT"))
    }

    // ------------------------------------------------------------ commands

    pub fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        let s = &self.engine.store;
        s.set_recording(!s.recording());
        cx.notify();
    }

    pub fn toggle_live(&mut self, cx: &mut Context<Self>) {
        if self.flows.paused {
            self.follow_end(cx);
        } else {
            self.flows.paused = true;
            cx.notify();
        }
    }

    pub fn replay(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        match self.engine.replay(id) {
            Ok(new) => self.reveal_new(new, window, cx),
            Err(e) => notify(bad, "Couldn't repeat the request", e, window, cx),
        }
    }

    fn replay_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.repeatable() {
            self.replay(id, window, cx);
        }
    }

    /// Select a flow and bring it into view.
    pub fn jump_to(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.follow = false;
        self.select(id, window, cx);
        if let Some(i) = self.flows.position(id) {
            self.scroll.scroll_to_item(i, ScrollStrategy::Center);
        }
    }

    pub fn resume_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.engine.breaks.resume_all();
        self.paused = self.engine.breaks.list();
        self.sync_paused(window, cx);
        cx.notify();
    }

    /// Select a flow that is about to appear at the end of the table.
    pub fn reveal_new(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.flows.apply(self.engine.store.get(id).map(|f| wirecraft_core::StoreEvent::Upsert { flow: Box::new(f.summary) }).into_iter().collect());
        self.select(id, window, cx);
        self.follow = true;
        self.scroll.scroll_to_bottom();
    }

    pub fn toggle_pin(&mut self, id: u64, cx: &mut Context<Self>) {
        if !self.flows.ctx.pinned.remove(&id) {
            self.flows.ctx.pinned.insert(id);
        }
        self.flows.refilter();
        cx.notify();
    }

    pub fn toggle_favourite(&mut self, host: &str, cx: &mut Context<Self>) {
        self.engine.edit_settings(|s| {
            if s.favourites.iter().any(|h| h == host) {
                s.favourites.retain(|h| h != host);
            } else {
                s.favourites.push(host.to_string());
            }
        });
        cx.notify();
    }

    pub fn copy(&self, text: String, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        let first: String = text.lines().next().unwrap_or("").chars().take(90).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        notify(ok, title.to_string(), first, window, cx);
    }

    pub fn copy_as(&self, id: u64, fmt: copyas::Format, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.engine.store.get(id) {
            let name = copyas::FORMATS.iter().find(|(f, _)| *f == fmt).map_or("", |f| f.1);
            self.copy(copyas::copy_as(fmt, &f), &format!("Copied as {name}"), window, cx);
        }
    }

    pub fn copy_urls(&self, window: &mut Window, cx: &mut Context<Self>) {
        let urls: Vec<String> = self.multi.iter().filter_map(|id| self.flows.get(*id)).map(format::full_url).collect();
        if !urls.is_empty() {
            self.copy(urls.join("\n"), if urls.len() == 1 { "Copied URL" } else { "Copied URLs" }, window, cx);
        }
    }

    pub fn delete(&mut self, ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>) {
        // the row below takes the selection, as in a mail program
        let next = ids.iter().filter_map(|id| self.flows.position(*id)).max().and_then(|i| self.flows.visible.get(i + 1)).copied();
        let pinned = self.flows.ctx.pinned.clone();
        let removed = self.engine.store.remove(&ids);
        if let Some(n) = next {
            self.select(n, window, cx);
        }
        self.offer_undo("Deleted", removed, pinned, window, cx);
        cx.notify();
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pinned = self.flows.ctx.pinned.clone();
        let removed = self.engine.store.clear();
        self.follow = true;
        self.offer_undo("Cleared", removed, pinned, window, cx);
        cx.notify();
    }

    /// Removed requests can be had back for as long as the message is there.
    fn offer_undo(&self, what: &str, removed: Vec<Flow>, pinned: std::collections::HashSet<u64>, window: &mut Window, cx: &mut Context<Self>) {
        struct Undo;
        let n = removed.len();
        if n == 0 {
            return;
        }
        let ws = cx.entity();
        let removed = std::rc::Rc::new(std::cell::RefCell::new(Some((removed, pinned))));
        let message = info(format!("{what} {} request{}", format::int(n), if n == 1 { "" } else { "s" }).into())
            .id::<Undo>()
            .action(move |_, _, cx| {
                let (ws, removed) = (ws.clone(), removed.clone());
                Button::new("undo").small().outline().label("Undo").on_click(cx.listener(move |message, _, window, cx| {
                    if let Some((flows, pinned)) = removed.take() {
                        ws.update(cx, |ws, cx| ws.restore(flows, pinned, cx));
                    }
                    message.dismiss(window, cx);
                }))
            })
            .timeout(Some(Duration::from_secs(10)));
        window.push_notification(message, cx);
    }

    fn restore(&mut self, flows: Vec<Flow>, pinned: std::collections::HashSet<u64>, cx: &mut Context<Self>) {
        self.engine.store.restore(flows);
        self.flows.ctx.pinned.extend(pinned);
        self.flows.reset(self.engine.store.summaries());
        self.count(cx);
    }

    /// Ask where to save, then run `write` on that path in the background.
    fn save_as(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        write: impl FnOnce(&Engine, PathBuf) -> R<String> + Send + 'static,
    ) {
        let asked = cx.prompt_for_new_path(&downloads_dir(), Some(name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = asked.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                let shown = path.display().to_string();
                job(&this.engine, window, cx, move |e| write(e, path), move |_, r, window, cx| match r {
                    Ok(title) => notify(ok, title, shown, window, cx),
                    Err(e) => notify(bad, "Couldn't save", e, window, cx),
                });
            });
        })
        .detach();
    }

    pub fn export_har(&mut self, ids: Option<Vec<u64>>, window: &mut Window, cx: &mut Context<Self>) {
        let name = if ids.is_some() { "wirecraft-selection.har" } else { "wirecraft-session.har" };
        self.save_as(name, window, cx, |e, path| e.export_har(ids, &path).map(|n| format!("Exported {n} request{}", if n == 1 { "" } else { "s" })));
    }

    pub fn save_body(&mut self, id: u64, response: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = self.flows.get(id) else { return };
        let last = f.path.split('?').next().and_then(|p| p.rsplit('/').next()).filter(|s| !s.is_empty()).unwrap_or("body");
        let name: String = last.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
        self.save_as(&name, window, cx, move |e, path| {
            let f = e.store.get(id).ok_or("The request no longer exists")?;
            let (b, h) = if response { (&f.resp_body, &f.resp_headers) } else { (&f.req_body, &f.req_headers) };
            std::fs::write(path, wirecraft_core::proxy::decoded_body(b, h).0).map_err(|e| e.to_string())?;
            Ok("Body saved".into())
        });
    }

    pub fn import_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Import".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let _ = this.update_in(cx, |this, window, cx| this.import(paths, window, cx));
        })
        .detach();
    }

    pub fn import(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            job(&self.engine, window, cx, move |e| e.import(&path), move |_, r, window, cx| match r {
                Ok(n) => notify(ok, format!("Imported {n} request{}", if n == 1 { "" } else { "s" }), name, window, cx),
                Err(e) => notify(bad, format!("Couldn't import {name}"), e, window, cx),
            });
        }
    }

    pub fn set_theme(&mut self, theme: &str, cx: &mut Context<Self>) {
        self.engine.edit_settings(|s| s.theme = theme.to_string());
        theme::apply(theme, cx);
        cx.notify();
    }

    pub fn never_decrypt(&mut self, host: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut cfg = self.engine.settings().intercept;
        if !cfg.never.iter().any(|h| h == host) {
            cfg.never.push(host.to_string());
        }
        self.engine.set_intercept(cfg);
        notify(info, format!("{host} won't be decrypted"), "New connections to it are tunnelled untouched.", window, cx);
    }

    pub fn toggle_system_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.engine.owns_system_proxy();
        job(&self.engine, window, cx, move |e| e.set_system_proxy(on), |this, r, window, cx| {
            match r {
                Ok(s) if s.enabled && this.trusted == Some(false) => {
                    let ws = cx.entity();
                    let message = Notification::warning("Browsers will warn about every HTTPS page until this computer trusts WireCraft's certificate.").title("System proxy on").action(move |_, _, cx| {
                        let ws = ws.clone();
                        Button::new("trust").small().primary().label("Certificate…").on_click(cx.listener(move |message, _, window, cx| {
                            ws.update(cx, |ws, cx| ws.open_setup(setup::Page::Certificate, window, cx));
                            message.dismiss(window, cx);
                        }))
                    });
                    window.push_notification(message, cx);
                }
                Ok(s) if s.enabled => notify(ok, "System proxy on", "The traffic of this computer now goes through WireCraft, until you switch it off or quit.", window, cx),
                Ok(_) => notify(ok, "System proxy off", "The earlier settings are back.", window, cx),
                Err(e) => notify(bad, "Couldn't change the system proxy", e, window, cx),
            }
            cx.notify();
        });
    }

    // ------------------------------------------------------------ panels

    fn show(&mut self, o: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.is_none() {
            self.overlay_return = window.focused(cx);
        }
        // these two put the cursor into their text field themselves
        if !matches!(o, Overlay::Palette(_) | Overlay::Compose(_)) {
            self.overlay_focus.focus(window, cx);
        }
        self.overlay = Some(o);
        cx.notify();
    }

    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.take().is_some() {
            self.overlay_return.take().unwrap_or_else(|| self.focus.clone()).focus(window, cx);
            cx.notify();
        }
    }

    pub fn open_rules(&mut self, kind: Kind, id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let ws = cx.entity();
        let engine = self.engine.clone();
        let v = cx.new(|cx| rules::RulesPanel::new(ws, engine, kind, id, window, cx));
        self.show(Overlay::Rules(v), window, cx);
    }

    /// Add a rule filled in from a captured request, and open it.
    pub fn rule_from(&mut self, kind: Kind, flow: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = self.engine.store.get(flow) else { return };
        let id = rules::add_from_flow(&self.engine, kind, &f);
        self.open_rules(kind, Some(id), window, cx);
    }

    pub fn block_host(&mut self, host: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.engine.edit_rules(|r| r.block.push(wirecraft_core::rules::Block { matcher: rules::matcher(host), ..Default::default() }));
        notify(info, format!("Blocking {host}"), "Requests to it get 403 Forbidden. Undo this under Rules ▸ Block.", window, cx);
    }

    pub fn open_compose(&mut self, from: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let ws = cx.entity();
        let flow = from.and_then(|id| self.engine.store.get(id));
        let v = cx.new(|cx| compose::Compose::new(ws, flow, window, cx));
        self.show(Overlay::Compose(v), window, cx);
    }

    pub fn compare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self.multi.iter().copied().collect();
        let [a, b] = ids[..] else {
            return notify(info, "Select two requests to compare", if cfg!(target_os = "macos") { "⌘-click a second row, then choose Compare." } else { "Ctrl+click a second row, then choose Compare." }, window, cx);
        };
        if let (Some(a), Some(b)) = (self.engine.store.get(a), self.engine.store.get(b)) {
            let ws = cx.entity();
            let v = cx.new(|cx| diff_view::DiffView::new(ws, a, b, cx));
            self.show(Overlay::Diff(v), window, cx);
        }
    }

    pub fn open_setup(&mut self, page: setup::Page, window: &mut Window, cx: &mut Context<Self>) {
        let ws = cx.entity();
        let engine = self.engine.clone();
        let v = cx.new(|cx| setup::Setup::new(ws, engine, page, window, cx));
        self.show(Overlay::Setup(v), window, cx);
    }

    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.overlay, Some(Overlay::Palette(_))) {
            return self.close_overlay(window, cx);
        }
        let ws = cx.entity();
        let v = cx.new(|cx| palette::Palette::new(ws, window, cx));
        self.show(Overlay::Palette(v), window, cx);
    }

    pub fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flows.chip = Chip::All;
        self.flows.source = None;
        self.set_query("", window, cx);
    }

    pub fn set_source(&mut self, s: Source, cx: &mut Context<Self>) {
        self.flows.source = if self.flows.source.as_ref() == Some(&s) { None } else { Some(s) };
        self.flows.refilter();
        cx.notify();
    }

    // ------------------------------------------------------------ updates

    fn start_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.background_spawn(async { updater::clean_up() }).detach();
        if cfg!(debug_assertions) {
            return; // a build from source shouldn't offer to replace itself
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(10)).await;
            loop {
                let alive = this.update_in(cx, |this, window, cx| {
                    if this.engine.settings().auto_update {
                        this.check_update(false, window, cx);
                    }
                });
                if alive.is_err() {
                    return;
                }
                cx.background_executor().timer(Duration::from_secs(6 * 3600)).await;
            }
        })
        .detach();
    }

    pub fn check_update(&mut self, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.update, updater::State::Checking | updater::State::Downloading(..) | updater::State::Ready(..)) {
            return;
        }
        self.update = updater::State::Checking;
        cx.notify();
        job(&self.engine, window, cx, |_| updater::check(), move |this, r, window, cx| {
            this.update = match r {
                Ok(Some(r)) if r.package.is_some() => return this.download_update(r, window, cx),
                Ok(Some(r)) => updater::State::Available(r),
                Ok(None) => updater::State::UpToDate,
                Err(e) if asked => updater::State::Failed(e),
                // being offline is not worth a message nobody asked for
                Err(e) => {
                    tracing::info!("update check: {e}");
                    updater::State::Idle
                }
            };
            cx.notify();
        });
    }

    fn download_update(&mut self, r: updater::Release, window: &mut Window, cx: &mut Context<Self>) {
        self.update = updater::State::Downloading(r.clone(), 0.);
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        cx.spawn(async move |this, cx| {
            while let Some(p) = rx.next().await {
                let _ = this.update(cx, |this, cx| {
                    if let updater::State::Downloading(_, at) = &mut this.update {
                        *at = p;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        let release = r.clone();
        let fetch = move |_: &Engine| {
            let mut sent = 0.;
            updater::download(&release, |p| {
                if p - sent >= 0.01 {
                    sent = p;
                    let _ = tx.unbounded_send(p);
                }
            })
        };
        job(&self.engine, window, cx, fetch, move |this, got, window, cx| {
            this.update = match got {
                Ok(path) => {
                    notify(info, format!("WireCraft {} is ready", r.version), "It installs when you choose Restart to update.", window, cx);
                    updater::State::Ready(r, path)
                }
                Err(e) => {
                    tracing::warn!("update: {e}");
                    updater::State::Failed(e)
                }
            };
            cx.notify();
        });
    }

    /// Install the downloaded version and quit. Asks first when that would lose captured requests.
    pub fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let updater::State::Ready(r, path) = self.update.clone() else { return };
        let n = self.flows.len();
        let go = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            let (r, path) = (r.clone(), path.clone());
            let work = move |e: &Engine| {
                e.restore_system_proxy();
                updater::install(&r, &path)
            };
            job(&this.engine, window, cx, work, |this, done, window, cx| match done {
                Ok(()) => cx.quit(),
                Err(e) => {
                    this.update = updater::State::Failed(e.clone());
                    notify(bad, "The update wasn't installed", e, window, cx);
                }
            });
        };
        if n == 0 {
            return go(self, window, cx);
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            "Restart to update?",
            Some(&format!("The {} captured requests are lost when WireCraft restarts. Save them as a session first to keep them.", format::int(n))),
            &["Restart", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, go);
            }
        })
        .detach();
    }
}

pub fn downloads_dir() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
    let d = home.join("Downloads");
    if d.is_dir() { d } else { home }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let width = f32::from(window.viewport_size().width);
        let main = self.render_main(window, cx);
        let overlay = self.overlay.as_ref().map(|o| {
            let top = matches!(o, Overlay::Palette(_));
            let content = match o {
                Overlay::Rules(v) => v.clone().into_any_element(),
                Overlay::Compose(v) => v.clone().into_any_element(),
                Overlay::Diff(v) => v.clone().into_any_element(),
                Overlay::Setup(v) => v.clone().into_any_element(),
                Overlay::Palette(v) => v.clone().into_any_element(),
                Overlay::Shortcuts => chrome::shortcuts(cx),
            };
            div()
                .id("scrim")
                .track_focus(&self.overlay_focus)
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .when(!top, |el| el.justify_center())
                .when(top, |el| el.pt(px(90.)))
                .bg(black().opacity(0.5))
                .on_click(cx.listener(|this, _, window, cx| this.close_overlay(window, cx)))
                .child(content)
        });
        v_flex()
            .id("workspace")
            .key_context("Workspace")
            .size_full()
            .relative()
            .bg(p.app)
            .text_color(p.text)
            .font_family(UI_FONT)
            .text_size(px(13.))
            .on_action(cx.listener(|this, _: &ToggleRecording, _, cx| this.toggle_recording(cx)))
            .on_action(cx.listener(|this, _: &ClearAll, window, cx| this.clear(window, cx)))
            .on_action(cx.listener(|this, _: &FocusFilter, window, cx| this.filter.focus(window, cx)))
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| this.open_palette(window, cx)))
            .on_action(cx.listener(|this, _: &ExportHar, window, cx| this.export_har(None, window, cx)))
            .on_action(cx.listener(|this, _: &ImportHar, window, cx| this.import_dialog(window, cx)))
            .on_action(cx.listener(|this, _: &ShowShortcuts, window, cx| this.show(Overlay::Shortcuts, window, cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.open_setup(setup::Page::General, window, cx)))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.saved.sidebar = !this.saved.sidebar;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, window, cx| {
                if this.overlay.is_some() {
                    this.close_overlay(window, cx);
                } else if this.flows.filtered() {
                    this.clear_filters(window, cx);
                }
            }))
            .on_drop(cx.listener(|this, files: &ExternalPaths, window, cx| this.import(files.paths().to_vec(), window, cx)))
            .child(self.render_toolbar(width, cx))
            .child(self.render_filter_bar(width, window, cx))
            .child(main)
            .child(self.render_status_bar(cx))
            .children(overlay)
    }
}
