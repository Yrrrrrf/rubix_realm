mod degree;
pub(crate) mod shortcuts;

use gpui::{Context, FontWeight, IntoElement, Window, div, prelude::*, rgb};
use gwa_ui::{Button, dp};

use crate::BezierApp;

pub(crate) use degree::DegreePicker;

pub(crate) fn header(
    app: &BezierApp,
    window: &Window,
    cx: &mut Context<BezierApp>,
) -> impl IntoElement {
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
                        .child("Bézier curves"),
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
                .child(degree::element(app, window, cx))
                .child(gwa_canvas::viewport_controls(app, cx))
                .child(Button::new(
                    "fit-drawing",
                    "Fit Drawing",
                    cx.listener(|app, _, _, cx| app.fit_drawing(cx)),
                ))
                .child(Button::new(
                    "reset-view",
                    "Reset View",
                    cx.listener(|app, _, _, cx| app.reset_view(cx)),
                ))
                .child(
                    Button::new(
                        "reset-drawing",
                        "Reset Drawing",
                        cx.listener(|app, _, _, cx| app.reset_drawing(cx)),
                    )
                    .primary(),
                ),
        )
}

pub(crate) fn footer(app: &BezierApp) -> impl IntoElement {
    let segments = app.chain.segment_count();
    let points = app.chain.placed_count();
    let remaining = app.chain.points_to_next_segment();
    let segment_label = if segments == 1 { "segment" } else { "segments" };
    let instruction = if remaining == 1 {
        "Move to preview · Click to place the endpoint".into()
    } else {
        format!("{remaining} clicks to complete the segment")
    };
    let current_count = app.chain.current_count();
    let selected_count = app.chain.selected_count();
    let ui_zoom = app.zoom.factor() * 100.;

    div()
        .flex()
        .flex_wrap()
        .flex_none()
        .justify_between()
        .gap(dp(6.))
        .text_size(dp(12.))
        .text_color(rgb(0x536075))
        .child(
            div()
                .debug_selector(move || format!("curve-{segments}-segments-{points}-points"))
                .child(format!("{segments} {segment_label} · {instruction}"))
                .when(current_count != selected_count, |status| {
                    status.child(div().debug_selector(|| "queued-point-count".into()).child(
                        format!("Next segment uses {selected_count} control points."),
                    ))
                }),
        )
        .child(div().child(format!(
            "Scroll or middle-drag to pan · Ctrl/Cmd+scroll or pinch to zoom · C to reset · UI zoom {ui_zoom:.0}%"
        )))
}
