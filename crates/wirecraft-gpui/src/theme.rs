//! Colours. The component library's theme is filled from the same palette, so its controls match ours.

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::*;

macro_rules! palette {
    ($($name:ident: $dark:literal, $light:literal;)*) => {
        #[derive(Clone, Copy)]
        pub struct Pal { $(pub $name: Hsla,)* }
        fn dark() -> Pal { Pal { $($name: rgb($dark).into(),)* } }
        fn light() -> Pal { Pal { $($name: rgb($light).into(),)* } }
    };
}

palette! {
    app: 0x0a0c0f, 0xe9ecf0;
    panel: 0x111418, 0xffffff;
    raised: 0x171b20, 0xf6f7f9;
    sunken: 0x0c0f12, 0xf1f3f6;
    hover: 0x1c2127, 0xeef1f5;
    selected: 0x232849, 0xe3e6ff;
    overlay: 0x1b2026, 0xffffff;
    line: 0x1e232a, 0xe8ebef;
    border: 0x2a3038, 0xd9dde3;
    strong: 0x3b434e, 0xc1c7cf;
    text: 0xe6e9ee, 0x14171c;
    text2: 0xa1aab6, 0x4d5663;
    text3: 0x7a8491, 0x6f7887;
    on_accent: 0x0a0c0f, 0xffffff;
    accent: 0x8b93ff, 0x4b52d6;
    accent_hover: 0xa5abff, 0x3c42b5;
    accent_soft: 0x1e2242, 0xebecff;
    accent_text: 0xb3b8ff, 0x3c42b5;
    ok: 0x3fcf8e, 0x16855a;
    ok_soft: 0x11281e, 0xe2f4ea;
    warn: 0xf2b544, 0x975f00;
    warn_soft: 0x2b2212, 0xfbf0d9;
    bad: 0xf2615a, 0xc42e29;
    bad_soft: 0x2c1516, 0xfde8e7;
    info: 0x4fb3ff, 0x1d6dbd;
    info_soft: 0x0f2236, 0xe3f0fc;
    violet: 0xc58fff, 0x7a3cc4;
    teal: 0x3fd0d6, 0x0a7f87;
    grey: 0x8a94a1, 0x646e7b;
    key: 0x8cc5ff, 0x1c5ea6;
    row_bad: 0x1d1214, 0xfdf2f1;
    row_pin: 0x161a2c, 0xf3f4ff;
}

impl Pal {
    pub fn method(&self, m: &str) -> Hsla {
        match m {
            "GET" => self.info,
            "POST" => self.ok,
            "PUT" => self.warn,
            "PATCH" => self.violet,
            "DELETE" => self.bad,
            _ => self.grey,
        }
    }

    pub fn status(&self, code: Option<u16>) -> Hsla {
        match code.map(|c| c / 100) {
            Some(1) => self.grey,
            Some(2) => self.ok,
            Some(3) => self.teal,
            Some(4) => self.warn,
            Some(5) => self.bad,
            _ => self.text3,
        }
    }
}

pub fn pal(cx: &App) -> Pal {
    if cx.theme().is_dark() { dark() } else { light() }
}

pub const UI_FONT: &str = "Inter";
pub const MONO_FONT: &str = "JetBrains Mono";

/// Apply the "system" / "dark" / "light" setting.
pub fn apply(setting: &str, cx: &mut App) {
    let mode = match setting {
        "light" => ThemeMode::Light,
        "dark" => ThemeMode::Dark,
        _ => cx.window_appearance().into(),
    };
    Theme::change(mode, None, cx);
    let p = if mode.is_dark() { dark() } else { light() };
    Theme::update(cx, |t| {
        t.font_family = UI_FONT.into();
        t.mono_font_family = MONO_FONT.into();
        t.font_size = px(13.);
        t.mono_font_size = px(12.);
        // at the top they would cover the filter and the address of the selected request
        t.notification.placement = Anchor::BottomRight;
        t.notification.margins.bottom = px(38.);
        t.radius = px(6.);
        t.radius_lg = px(10.);
        let mut code = (*t.highlight_theme).clone();
        code.style.editor_background = Some(p.sunken);
        code.style.editor_gutter_background = Some(p.sunken);
        code.style.editor_active_line = Some(p.hover.opacity(0.4));
        code.style.editor_line_number = Some(p.text3);
        code.style.editor_active_line_number = Some(p.text2);
        t.highlight_theme = std::sync::Arc::new(code);
        let c = &mut t.colors;
        c.background = p.panel;
        c.foreground = p.text;
        c.border = p.border;
        c.input = p.border;
        c.muted = p.sunken;
        c.muted_foreground = p.text3;
        c.accent = p.hover;
        c.accent_foreground = p.text;
        c.popover = p.overlay;
        c.popover_foreground = p.text;
        c.primary = p.accent;
        c.primary_hover = p.accent_hover;
        c.primary_active = p.accent_hover;
        c.primary_foreground = p.on_accent;
        c.button_primary = p.accent;
        c.button_primary_hover = p.accent_hover;
        c.button_primary_active = p.accent_hover;
        c.button_primary_foreground = p.on_accent;
        c.secondary = p.raised;
        c.secondary_hover = p.hover;
        c.secondary_active = p.selected;
        c.secondary_foreground = p.text;
        c.ring = p.accent;
        c.caret = p.accent;
        c.selection = p.accent.opacity(0.3);
        c.link = p.accent_text;
        c.success = p.ok;
        c.warning = p.warn;
        c.danger = p.bad;
        c.info = p.info;
        c.title_bar = p.raised;
        c.title_bar_border = p.border;
        c.scrollbar_thumb = p.strong.opacity(0.7);
        c.scrollbar_thumb_hover = p.strong;
        c.switch = p.strong;
        c.drag_border = p.accent;
    });
}
