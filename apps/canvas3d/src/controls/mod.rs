use gpui::{Context, FontWeight, IntoElement, div, prelude::*, rgb};
use gwa_ui::{Button, dp};

use crate::{Canvas3DApp, Canvas3DHost, PresetView};

/// Reusable 3D viewport toolbar controls: Grid, Axes, Wireframe, Gyroscope, Projection.
pub fn viewport_controls<V: Canvas3DHost>(host: &V, cx: &mut Context<V>) -> impl IntoElement {
    let vp = host.viewport();
    let grid_label = if vp.show_grid {
        "Grid: On"
    } else {
        "Grid: Off"
    };
    let axes_label = if vp.show_axes {
        "Axes: On"
    } else {
        "Axes: Off"
    };
    let wire_label = if vp.wireframe {
        "Wire: On"
    } else {
        "Wire: Off"
    };
    let gyro_label = if vp.show_gyroscope {
        "Gyro: On"
    } else {
        "Gyro: Off"
    };
    let proj_label = vp.camera.projection.label();
    let nav_label = vp.nav.label();
    let lens_label = vp.camera.lens.label();
    let reticle_label = if vp.show_reticle {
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
            "toggle-axes",
            axes_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().toggle_axes();
                cx.notify();
            }),
        ))
        .child(Button::new(
            "toggle-wireframe",
            wire_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().toggle_wireframe();
                cx.notify();
            }),
        ))
        .child(Button::new(
            "toggle-gyro",
            gyro_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().toggle_gyroscope();
                cx.notify();
            }),
        ))
        .child(Button::new(
            "toggle-projection",
            proj_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().toggle_projection();
                cx.notify();
            }),
        ))
        .child(Button::new(
            "toggle-nav",
            nav_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().toggle_nav_mode();
                cx.notify();
            }),
        ))
        .child(Button::new(
            "cycle-lens",
            lens_label,
            cx.listener(|host: &mut V, _, _, cx| {
                host.viewport_mut().cycle_lens();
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

pub(crate) fn header(app: &Canvas3DApp, cx: &mut Context<Canvas3DApp>) -> impl IntoElement {
    let cam = app.viewport.camera;
    let yaw = cam.yaw_degrees();
    let pitch = cam.pitch_degrees();
    let dist = cam.distance;
    let proj = cam.projection.label();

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
                .flex_wrap()
                .items_center()
                .gap(dp(10.))
                .child(
                    div()
                        .text_size(dp(25.))
                        .font_weight(FontWeight::BOLD)
                        .child("Canvas 3D"),
                )
                .child(
                    div()
                        .debug_selector(move || format!("camera-pose-{yaw}-{pitch}-{proj}"))
                        .px(dp(8.))
                        .py(dp(4.))
                        .rounded(dp(6.))
                        .border_1()
                        .border_color(rgb(0xd8dfeb))
                        .bg(rgb(0xffffff))
                        .text_size(dp(12.))
                        .text_color(rgb(0x334155))
                        .child(format!(
                            "Yaw {yaw}° · Pitch {pitch}° · Dist {dist:.1} · {proj}"
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(dp(6.))
                .child(viewport_controls(app, cx))
                .child(Button::new(
                    "snap-iso",
                    "Iso",
                    cx.listener(|app, _, _, cx| app.snap_to(PresetView::Isometric, cx)),
                ))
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

pub(crate) fn footer(app: &Canvas3DApp) -> impl IntoElement {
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
            "WASD move · Q/E down/up · Arrows turn · =/- zoom · Shift faster · F fly · V lens · C reticle · Z wire · G grid · P proj · R reset",
        )
        .child(format!("UI zoom {ui_zoom:.0}%"))
}
