use gpui::{Context, FontWeight, IntoElement, div, prelude::*, rgb};
use gwa_ui::{Button, dp};

use crate::{CanvasApp, CanvasHost};

/// Reusable canvas toolbar controls: Grid toggle and Reticle toggle.
pub fn viewport_controls<V: CanvasHost>(host: &V, cx: &mut Context<V>) -> impl IntoElement {
    let grid_label = if host.viewport().show_grid {
        "Grid: On"
    } else {
        "Grid: Off"
    };
    let reticle_label = if host.viewport().show_reticle {
        "Reticle: On"
    } else {
        "Reticle: Off"
    };

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(dp(6.))
        .child(Button::new(
            "toggle-grid",
            grid_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().toggle_grid();
                cx.notify();
            }),
        ))
        .child(Button::new(
            "toggle-reticle",
            reticle_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().toggle_reticle();
                cx.notify();
            }),
        ))
}

pub(crate) fn header(app: &CanvasApp, cx: &mut Context<CanvasApp>) -> impl IntoElement {
    let canvas_zoom_pct = app.viewport.camera.zoom_percent().round() as i64;

    div()
        .flex()
        .flex_wrap()
        .flex_none()
        .justify_between()
        .items_center()
        .gap(dp(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(dp(10.))
                .child(
                    div()
                        .text_size(dp(25.))
                        .font_weight(FontWeight::BOLD)
                        .child("Canvas"),
                )
                .child(
                    div()
                        .debug_selector(move || format!("canvas-zoom-{canvas_zoom_pct}"))
                        .px(dp(8.))
                        .py(dp(4.))
                        .rounded(dp(6.))
                        .border_1()
                        .border_color(rgb(0xd8dfeb))
                        .bg(rgb(0xffffff))
                        .text_size(dp(12.))
                        .text_color(rgb(0x334155))
                        .child(format!("Zoom {canvas_zoom_pct}%")),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(dp(8.))
                .child(viewport_controls(app, cx))
                .child(
                    Button::new(
                        "reset-view",
                        "Reset View",
                        cx.listener(|app, _, _, cx| app.reset_view(cx)),
                    )
                    .primary(),
                ),
        )
}

pub(crate) fn footer(app: &CanvasApp) -> impl IntoElement {
    let ui_zoom = app.zoom.factor() * 100.;

    div()
        .flex()
        .flex_wrap()
        .flex_none()
        .justify_between()
        .gap(dp(6.))
        .text_size(dp(12.))
        .text_color(rgb(0x536075))
        .child("Scroll or middle-drag to pan · Ctrl/Cmd+scroll or pinch to zoom")
        .child(format!("UI zoom {ui_zoom:.0}%"))
}
