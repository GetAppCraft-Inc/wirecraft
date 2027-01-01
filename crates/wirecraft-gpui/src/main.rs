//! WireCraft, drawn with GPUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod copyas;
mod diff;
mod engine;
mod format;
mod instance;
mod proto;
mod query;
mod splash;
mod theme;
mod ui;
mod ui_state;
mod updater;

/// Passed to the program an update starts: wait for the old one to quit instead of handing over to it.
pub const RELAUNCHED: &str = "--relaunched";

/// The log file is kept in `<data>/wirecraft/logs`; it starts again once it has grown past this at launch.
const LOG_CAP: u64 = 5 << 20;

fn init_logging() {
    use tracing_subscriber::prelude::*;
    use tracing_subscriber::{EnvFilter, fmt};
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn,wirecraft_core=info,wirecraft_backend=info,wirecraft=info"));
    let dir = engine::logs_dir();
    let path = dir.join("wirecraft.log");
    let file = std::fs::create_dir_all(&dir).ok().and_then(|_| {
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > LOG_CAP) {
            let _ = std::fs::rename(&path, dir.join("wirecraft.log.1"));
        }
        std::fs::OpenOptions::new().create(true).append(true).open(&path).ok()
    });
    // standard output belongs to the test driver
    let registry = tracing_subscriber::registry().with(filter).with(fmt::layer().with_writer(std::io::stderr));
    match file {
        Some(f) => registry.with(fmt::layer().with_ansi(false).with_writer(std::sync::Mutex::new(f))).init(),
        None => registry.init(),
    }
    // panics end up in the log file too, not only on a stderr nobody sees
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        default_hook(info);
    }));
}

fn main() {
    let relaunched = std::env::args().any(|a| a == RELAUNCHED);
    // a second launch only brings the running window forward
    let Some(instance) = instance::acquire(relaunched) else { return };
    init_logging();
    tracing::info!("WireCraft {} starting", engine::VERSION);
    gpui_kit::application().with_assets(assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        assets::load_fonts(cx);
        ui::init(cx);
        splash::start(instance, cx);
    });
}
