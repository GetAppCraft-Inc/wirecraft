//! The splash window. It opens at once, says what is really happening, and gives way to the main window as soon as
//! the proxy has started (or failed to).

use std::time::{Duration, Instant};

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::engine::{Engine, VERSION};
use crate::instance::Instance;
use crate::theme::{apply, pal};
use crate::ui;

/// Shown at least this long, so that it reads as a greeting rather than a flicker.
const MIN_SHOWN: Duration = Duration::from_millis(900);

struct Splash {
    status: SharedString,
    failed: bool,
}

impl Render for Splash {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let track = px(200.);
        v_flex()
            .size_full()
            .relative()
            .items_center()
            .justify_center()
            .bg(linear_gradient(180., linear_color_stop(p.accent_soft, 0.), linear_color_stop(p.panel, 0.75)))
            .border_1()
            .border_color(p.border)
            .text_color(p.text)
            .child(
                img("logo.png").size(px(112.)).with_animation(
                    "rise",
                    Animation::new(Duration::from_millis(450)).with_easing(ease_out_quint()),
                    |el, t| el.opacity(t).mt(px(10. * (1. - t))),
                ),
            )
            .child(div().mt_4().text_size(px(24.)).font_weight(FontWeight::SEMIBOLD).child("WireCraft"))
            .child(div().mt_1().text_size(px(12.5)).text_color(p.text2).child("HTTPS debugging proxy"))
            .child(
                div()
                    .mt_5()
                    .w(track)
                    .h(px(3.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(p.border)
                    .when(!self.failed, |el| {
                        el.child(div().h_full().w(px(70.)).rounded_full().bg(p.accent).with_animation(
                            "slide",
                            Animation::new(Duration::from_millis(1100)).repeat().with_easing(ease_in_out),
                            move |el, t| el.ml(px(-70.) + (track + px(70.)) * t),
                        ))
                    }),
            )
            .child(
                div()
                    .mt_3()
                    .max_w(px(380.))
                    .text_size(px(11.5))
                    .text_color(if self.failed { p.bad } else { p.text3 })
                    .child(self.status.clone()),
            )
            .child(
                h_flex().absolute().bottom(px(12.)).w_full().justify_center().text_size(px(11.)).text_color(p.text3).child(format!("Version {VERSION}")),
            )
    }
}

pub fn start(instance: Instance, cx: &mut App) {
    apply(&wirecraft_backend::settings::Settings::load().theme, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(460.), px(330.)), cx))),
        titlebar: None,
        is_resizable: false,
        is_minimizable: false,
        app_id: Some("dev.wirecraft.app".into()),
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Splash { status: "Loading settings and certificate…".into(), failed: false }));
    let (tx, mut progress) = mpsc::unbounded::<&'static str>();
    let engine = cx.background_spawn(async move {
        let engine = Engine::open()?;
        let _ = tx.unbounded_send("Starting the proxy…");
        if !engine.restart().running() {
            // never leave every app on the machine pointed at a proxy that isn't there
            engine.restore_system_proxy();
        }
        let _ = tx.unbounded_send("Opening the window…");
        Ok::<_, String>(engine)
    });
    cx.spawn(async move |cx| {
        let splash = opened.await.inspect_err(|e| tracing::warn!("splash window: {e}")).ok();
        let shown = Instant::now();
        while let Some(s) = progress.next().await {
            if let Some((_, v)) = &splash {
                v.update(cx, |v, cx| {
                    v.status = s.into();
                    cx.notify();
                });
            }
        }
        let engine = match engine.await {
            Ok(e) => e,
            Err(e) => {
                tracing::error!("{e}");
                if let Some((_, v)) = &splash {
                    v.update(cx, |v, cx| {
                        v.status = e.into();
                        v.failed = true;
                        cx.notify();
                    });
                }
                cx.background_executor().timer(Duration::from_secs(8)).await;
                cx.update(|cx| cx.quit());
                return;
            }
        };
        cx.background_executor().timer(MIN_SHOWN.saturating_sub(shown.elapsed())).await;
        let main = cx.update(|cx| ui::open(engine, instance, cx)).await;
        // only now, so that there is never a moment without a window (which would end the program)
        if let Some((w, _)) = splash {
            let _ = w.update(cx, |_, window, _| window.remove_window());
        }
        if let Err(e) = main {
            tracing::error!("main window: {e:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
