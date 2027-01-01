//! Icons, the owl and the fonts, all built into the program.

use std::borrow::Cow;

use gpui_kit::assets::{Assets as Components, icon_assets};
use gpui_kit::component::Icon;
use gpui_kit::*;

icon_assets!(
    Extra,
    [
        Activity, AppWindow, Ban, Braces, ArrowDownToLine, ArrowUpDown, ArrowUpFromLine, CircleDot, CirclePause, Clock, CodeXml, Download, FileDiff, Funnel,
        Keyboard, Link, ListChecks, ListFilter, Lock, LockOpen, MapPin, Monitor, OctagonPause, Pencil, Pin, Plug, Repeat, Route, Save,
        Send, Shield, ShieldAlert, ShieldCheck, Smartphone, SunMoon, Timer, Trash, Upload, WandSparkles
    ]
);

const LOGO: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/dev.wirecraft.app.png");
const LOGO_SMALL: &[u8] = include_bytes!("../../../assets/app-icon/wirecraft-small.webp");

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match path {
            "logo.png" => Ok(Some(Cow::Borrowed(LOGO))),
            "logo-small.webp" => Ok(Some(Cow::Borrowed(LOGO_SMALL))),
            _ => match Extra.load(path)? {
                Some(b) => Ok(Some(b)),
                None => Components.load(path),
            },
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut v = Components.list(path)?;
        v.extend(Extra.list(path)?);
        Ok(v)
    }
}

/// An icon by its Lucide file name. It has to be listed in `Extra` or be one of the component library's own.
pub fn icon(name: &str) -> Icon {
    Icon::empty().path(format!("icons/{name}.svg"))
}

pub fn load_fonts(cx: &App) {
    let fonts = [
        include_bytes!("../fonts/Inter-Regular.ttf").as_slice(),
        include_bytes!("../fonts/Inter-Medium.ttf"),
        include_bytes!("../fonts/Inter-SemiBold.ttf"),
        include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
        include_bytes!("../fonts/JetBrainsMono-Bold.ttf"),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts.into_iter().map(Cow::Borrowed).collect()) {
        tracing::warn!("fonts: {e}");
    }
}
