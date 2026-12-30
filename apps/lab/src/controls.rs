//! The lab's chrome: experiment rail, stage header with transport, and inspector.

use gpui::{
    App, ClickEvent, Context, Div, ElementId, FontWeight, IntoElement, PathBuilder, SharedString,
    Stateful, Window, canvas, div, point, prelude::*, px, relative, rgb, rgba,
};
use gwa_canvas3d::{LensFilter, NavMode, PresetView, Projection, Vec3};
use gwa_ui::dp;

use crate::{
    Experiment, LabApp, SPEEDS,
    experiments::{chaos, solids::PlatonicGallery, waves},
    style::*,
};

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

// ---------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------

/// Anything clickable: reachable with Tab, activated by click, Enter or Space.
fn pressable(id: impl Into<ElementId>, on_click: Handler) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .cursor_pointer()
        .border_1()
        .border_color(rgba(0x00000000))
        .focus_visible(|s| s.border_color(rgb(BRASS)))
        .on_click(on_click)
}

/// A key the user can press instead of clicking.
fn keycap(key: &'static str) -> Div {
    div()
        .flex_none()
        .px(dp(5.))
        .min_w(dp(18.))
        .flex()
        .justify_center()
        .rounded(dp(4.))
        .border_1()
        .border_color(rgb(RULE))
        .text_size(dp(10.5))
        .line_height(relative(1.45))
        .text_color(rgb(FADED))
        .child(key)
}

fn math(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(MATH_FONT)
        .italic()
        .whitespace_nowrap()
        .child(text.into())
}

fn swatch(color: u32, size: f32) -> Div {
    div()
        .flex_none()
        .size(dp(size))
        .rounded_full()
        .bg(rgb(color))
}

/// A switch whose track fills with brass when on.
fn switch(on: bool) -> Div {
    div()
        .flex_none()
        .w(dp(28.))
        .h(dp(16.))
        .p(dp(2.))
        .rounded_full()
        .flex()
        .when(on, |d| d.justify_end())
        .bg(rgb(if on { BRASS } else { RULE }))
        .child(
            div()
                .size(dp(12.))
                .rounded_full()
                .bg(rgb(if on { INK } else { FADED })),
        )
}

fn toggle_row(
    id: &'static str,
    label: &'static str,
    key: Option<&'static str>,
    on: bool,
    on_click: Handler,
) -> Stateful<Div> {
    pressable(id, on_click)
        .flex()
        .items_center()
        .gap(dp(10.))
        .px(dp(8.))
        .py(dp(5.))
        .rounded(dp(6.))
        .hover(|s| s.bg(rgb(DECK_RAISED)))
        .child(switch(on))
        .child(
            div()
                .flex_1()
                .text_size(dp(13.))
                .text_color(rgb(if on { PAPER } else { FADED }))
                .child(label),
        )
        .when_some(key, |d, k| d.child(keycap(k)))
}

/// Mutually exclusive options; the chosen one is filled with brass.
fn segmented(items: Vec<(ElementId, SharedString, bool, Handler)>) -> Div {
    div()
        .flex()
        .flex_none()
        .p(dp(2.))
        .gap(dp(2.))
        .rounded(dp(7.))
        .bg(rgb(INK))
        .border_1()
        .border_color(rgb(RULE))
        .children(items.into_iter().map(|(id, label, active, on_click)| {
            pressable(id, on_click)
                .flex_1()
                .flex()
                .justify_center()
                .px(dp(10.))
                .py(dp(3.))
                .rounded(dp(5.))
                .text_size(dp(12.5))
                .whitespace_nowrap()
                .map(|d| {
                    if active {
                        d.bg(rgb(BRASS))
                            .text_color(rgb(INK))
                            .font_weight(FontWeight::BOLD)
                    } else {
                        d.text_color(rgb(FADED))
                            .hover(|s| s.text_color(rgb(PAPER)).bg(rgb(DECK_RAISED)))
                    }
                })
                .child(label)
        }))
}

/// A quiet outlined button with an optional key hint.
fn chip(
    id: &'static str,
    label: &'static str,
    key: Option<&'static str>,
    on_click: Handler,
) -> Stateful<Div> {
    pressable(id, on_click)
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(8.))
        .px(dp(10.))
        .py(dp(4.))
        .rounded(dp(7.))
        .border_color(rgb(RULE))
        .text_size(dp(12.5))
        .text_color(rgb(PAPER))
        .hover(|s| s.bg(rgb(DECK_RAISED)))
        .child(label)
        .when_some(key, |d, k| d.child(keycap(k)))
}

fn section(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(dp(6.))
        .pt(dp(14.))
        .border_t_1()
        .border_color(rgb(RULE))
        .child(
            div()
                .text_size(dp(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(FADED))
                .child(title),
        )
}

fn readout(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(dp(8.))
        .text_size(dp(12.5))
        .child(div().text_color(rgb(FADED)).child(label.into()))
        .child(div().text_color(rgb(PAPER)).child(value.into()))
}

fn listener<F>(cx: &mut Context<LabApp>, f: F) -> Handler
where
    F: Fn(&mut LabApp, &mut Context<LabApp>) + 'static,
{
    Box::new(cx.listener(move |app, _: &ClickEvent, _, cx| f(app, cx)))
}

fn vec3(v: Vec3) -> String {
    format!("{:+6.1} {:+6.1} {:+6.1}", v.x, v.y, v.z)
}

// ---------------------------------------------------------------------------
// Rail: which experiment is on the bench
// ---------------------------------------------------------------------------

pub(crate) fn rail(app: &LabApp, compact: bool, cx: &mut Context<LabApp>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(dp(if compact { 132. } else { 228. }))
        .h_full()
        .bg(rgb(DECK))
        .border_r_1()
        .border_color(rgb(RULE))
        .child(
            div()
                .px(dp(20.))
                .pt(dp(22.))
                .pb(dp(18.))
                .text_size(dp(19.))
                .font_weight(FontWeight::BOLD)
                .child("3D Lab"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(dp(2.))
                .children(Experiment::ALL.into_iter().map(|exp| {
                    let active = app.active == exp;
                    pressable(
                        exp.id(),
                        listener(cx, move |app, cx| app.select_experiment(exp, cx)),
                    )
                    .debug_selector(move || exp.id().into())
                    .flex()
                    .flex_col()
                    .gap(dp(2.))
                    .pl(dp(17.))
                    .pr(dp(14.))
                    .py(dp(10.))
                    .relative()
                    .when(active, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(dp(3.))
                                .bg(rgb(BRASS)),
                        )
                    })
                    .when(active, |d| d.bg(rgb(DECK_RAISED)))
                    .when(!active, |d| d.hover(|s| s.bg(rgb(DECK_RAISED))))
                    .child(
                        div()
                            .text_size(dp(14.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(if active { PAPER } else { FADED }))
                            .child(exp.label()),
                    )
                    .when(!compact, |d| {
                        d.child(
                            math(exp.equation())
                                .text_size(dp(13.))
                                .text_color(rgb(if active { BRASS } else { FADED })),
                        )
                    })
                })),
        )
        .child(div().flex_1())
        .when(app.zoom_percent() != 100, |d| {
            d.child(
                div()
                    .px(dp(20.))
                    .pb(dp(16.))
                    .text_size(dp(11.5))
                    .text_color(rgb(FADED))
                    .child(format!("Interface at {}%", app.zoom_percent())),
            )
        })
}

// ---------------------------------------------------------------------------
// Stage header: what is running and how fast
// ---------------------------------------------------------------------------

pub(crate) fn stage_header(app: &LabApp, cx: &mut Context<LabApp>) -> impl IntoElement {
    let exp = app.active;
    let play = pressable("toggle-play", listener(cx, |app, cx| app.toggle_pause(cx)))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(8.))
        .px(dp(14.))
        .py(dp(5.))
        .rounded(dp(7.))
        .text_size(dp(13.))
        .font_weight(FontWeight::BOLD)
        .map(|d| {
            if app.paused {
                d.bg(rgb(BRASS))
                    .text_color(rgb(INK))
                    .hover(|s| s.bg(rgb(BRASS_HOVER)))
                    .child("Play")
            } else {
                d.border_color(rgb(RULE))
                    .text_color(rgb(PAPER))
                    .hover(|s| s.bg(rgb(DECK_RAISED)))
                    .child("Pause")
            }
        });

    let speeds = SPEEDS
        .iter()
        .enumerate()
        .map(|(i, s)| {
            (
                ElementId::from(("speed", i)),
                SharedString::from(format!("{s}×")),
                app.speed_index() == i,
                listener(cx, move |app, cx| app.set_speed_index(i, cx)),
            )
        })
        .collect();

    div()
        .flex()
        .flex_wrap()
        .flex_none()
        .items_end()
        .justify_between()
        .gap(dp(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w(dp(260.))
                .flex_1()
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(dp(14.))
                        .child(
                            div()
                                .text_size(dp(24.))
                                .font_weight(FontWeight::BOLD)
                                .child(exp.label()),
                        )
                        .child(
                            math(exp.equation())
                                .text_size(dp(16.))
                                .text_color(rgb(BRASS)),
                        ),
                )
                .child(
                    div()
                        .text_size(dp(13.))
                        .text_color(rgb(FADED))
                        .child(exp.summary()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(dp(8.))
                .child(play)
                .child(segmented(speeds))
                .child(
                    pressable(
                        "toggle-turntable",
                        listener(cx, |app, cx| app.toggle_turntable(cx)),
                    )
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .px(dp(10.))
                    .py(dp(4.))
                    .rounded(dp(7.))
                    .border_color(rgb(RULE))
                    .text_size(dp(12.5))
                    .hover(|s| s.bg(rgb(DECK_RAISED)))
                    .child(switch(app.turntable))
                    .child("Turntable")
                    .child(keycap("T")),
                )
                .child(chip(
                    "reset-sim",
                    "Restart",
                    Some("⌫"),
                    listener(cx, |app, cx| app.reset_sim(cx)),
                )),
        )
}

// ---------------------------------------------------------------------------
// Inspector: live readouts for the experiment, then the camera
// ---------------------------------------------------------------------------

pub(crate) fn inspector(app: &LabApp, cx: &mut Context<LabApp>) -> impl IntoElement {
    let body = match app.active {
        Experiment::Orrery => orrery_panel(app, cx),
        Experiment::Waves => waves_panel(app, cx),
        Experiment::Chaos => chaos_panel(app),
        Experiment::Solids => solids_panel(app, cx),
    };

    div()
        .id("inspector")
        .flex()
        .flex_col()
        .flex_none()
        .w(dp(300.))
        .h_full()
        .overflow_y_scroll()
        .bg(rgb(DECK))
        .border_l_1()
        .border_color(rgb(RULE))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(dp(16.))
                .px(dp(18.))
                .pt(dp(22.))
                .pb(dp(22.))
                .child(body)
                .child(camera_panel(app, cx))
                .child(lens_panel(app, cx))
                .child(view_panel(app, cx)),
        )
}

fn orrery_panel(app: &LabApp, cx: &mut Context<LabApp>) -> Div {
    let orrery = &app.orrery;
    let bodies = orrery.bodies();
    let selected = orrery.selected;

    div()
        .flex()
        .flex_col()
        .gap(dp(10.))
        .child(readout("Elapsed", format!("{:.1} s", orrery.time)))
        .child(
            section("Bodies").child(div().flex().flex_col().gap(dp(1.)).children(
                bodies.into_iter().enumerate().map(|(i, body)| {
                    let active = selected == Some(i);
                    pressable(
                        ("body", i),
                        listener(cx, move |app, cx| {
                            app.orrery.select(i);
                            cx.notify();
                        }),
                    )
                    .flex()
                    .items_center()
                    .gap(dp(10.))
                    .px(dp(8.))
                    .py(dp(5.))
                    .rounded(dp(6.))
                    .map(|d| {
                        if active {
                            d.bg(rgb(DECK_RAISED)).border_color(rgb(BRASS))
                        } else {
                            d.hover(|s| s.bg(rgb(DECK_RAISED)))
                        }
                    })
                    .child(swatch(body.color, 10.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(div().text_size(dp(13.)).child(body.name))
                            .child(
                                div()
                                    .text_size(dp(11.5))
                                    .text_color(rgb(FADED))
                                    .child(body.kind),
                            ),
                    )
                    .when_some(body.orbit, |d, (r, period)| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .text_size(dp(11.5))
                                .text_color(rgb(FADED))
                                .child(format!("r {r:.2}"))
                                .child(format!("T {period:.1} s")),
                        )
                    })
                }),
            )),
        )
        .child(match orrery.selected_distance() {
            Some(d) => readout("Distance from Helios", format!("{d:.2}")),
            None => hint("Pick a body to see its distance from the star."),
        })
}

fn waves_panel(app: &LabApp, cx: &mut Context<LabApp>) -> Div {
    let ages = app.waves.ripple_ages();
    let count = ages.len();

    div()
        .flex()
        .flex_col()
        .gap(dp(10.))
        .child(readout("Steady sources", "2"))
        .child(readout(
            "Ripples",
            format!("{count} of {}", waves::MAX_RIPPLES),
        ))
        .child(section("Ripples").child(if ages.is_empty() {
            hint("Click the surface to drop one. The oldest gives way after six.")
        } else {
            div()
                .flex()
                .flex_col()
                .gap(dp(6.))
                .children(ages.into_iter().map(|age| {
                    let left = (1.0 - age / waves::RIPPLE_LIFETIME).clamp(0.0, 1.0) as f32;
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(10.))
                        .text_size(dp(12.))
                        .child(
                            div().flex_1().h(dp(4.)).rounded_full().bg(rgb(RULE)).child(
                                div()
                                    .h_full()
                                    .w(relative(left))
                                    .rounded_full()
                                    .bg(rgb(BRASS)),
                            ),
                        )
                        .child(
                            div()
                                .w(dp(44.))
                                .flex()
                                .justify_end()
                                .text_color(rgb(FADED))
                                .child(format!("{age:.1} s")),
                        )
                }))
        }))
        .when(count > 0, |d| {
            d.child(chip(
                "clear-ripples",
                "Clear ripples",
                None,
                listener(cx, |app, cx| {
                    app.waves.clear_ripples();
                    cx.notify();
                }),
            ))
        })
}

fn chaos_panel(app: &LabApp) -> Div {
    let (a, b) = app.chaos.states();
    let history: Vec<f64> = app.chaos.divergence_history().iter().copied().collect();

    div()
        .flex()
        .flex_col()
        .gap(dp(10.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(dp(2.))
                .text_size(dp(14.))
                .child(math("dx/dt = σ(y − x)"))
                .child(math("dy/dt = x(ρ − z) − y"))
                .child(math("dz/dt = xy − βz")),
        )
        .child(
            div()
                .flex()
                .gap(dp(16.))
                .text_size(dp(12.5))
                .child(param("σ", format!("{}", chaos::SIGMA)))
                .child(param("ρ", format!("{}", chaos::RHO)))
                .child(param("β", "8/3".to_string())),
        )
        .child(
            section("Trajectories")
                .child(trajectory(0x818cf8, "A", a))
                .child(trajectory(0xf97316, "B", b)),
        )
        .child(
            section("Separation")
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(dp(8.))
                        .child(
                            div()
                                .text_size(dp(22.))
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{:.3}", app.chaos.divergence())),
                        )
                        .child(
                            div()
                                .text_size(dp(12.))
                                .text_color(rgb(FADED))
                                .child(format!("from {}", chaos::INITIAL_OFFSET)),
                        ),
                )
                .child(sparkline(history))
                .child(hint(
                    "Log scale. Growth is exponential until the gap fills the attractor.",
                )),
        )
}

fn param(symbol: &'static str, value: String) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(dp(5.))
        .child(math(symbol).text_size(dp(14.)).text_color(rgb(BRASS)))
        .child(value)
}

fn trajectory(color: u32, name: &'static str, state: Vec3) -> Div {
    div()
        .flex()
        .items_center()
        .gap(dp(10.))
        .text_size(dp(12.5))
        .child(swatch(color, 10.))
        .child(div().w(dp(14.)).font_weight(FontWeight::BOLD).child(name))
        .child(
            div()
                .text_color(rgb(FADED))
                .whitespace_nowrap()
                .child(vec3(state)),
        )
}

/// Separation over the last few seconds, log-scaled from the starting offset.
fn sparkline(samples: Vec<f64>) -> impl IntoElement {
    div()
        .h(dp(64.))
        .w_full()
        .rounded(dp(6.))
        .bg(rgb(INK))
        .border_1()
        .border_color(rgb(RULE))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    if samples.len() < 2 {
                        return;
                    }
                    let lo = chaos::INITIAL_OFFSET.ln();
                    let hi = 40f64.ln();
                    let pad = 6.0f32;
                    let w = f32::from(bounds.size.width) - pad * 2.0;
                    let h = f32::from(bounds.size.height) - pad * 2.0;
                    let n = samples.len() - 1;
                    let mut path = PathBuilder::stroke(px(1.5));
                    for (i, s) in samples.iter().enumerate() {
                        let t = ((s.max(1e-9).ln() - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
                        let p = point(
                            bounds.origin.x + px(pad + w * i as f32 / n as f32),
                            bounds.origin.y + px(pad + h * (1.0 - t)),
                        );
                        if i == 0 {
                            path.move_to(p);
                        } else {
                            path.line_to(p);
                        }
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, rgb(BRASS));
                    }
                },
            )
            .size_full(),
        )
}

fn solids_panel(app: &LabApp, cx: &mut Context<LabApp>) -> Div {
    let selected = app.solids.selected;
    let header = ["V", "E", "F", "χ"];

    div()
        .flex()
        .flex_col()
        .gap(dp(10.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(dp(1.))
                .child(
                    div()
                        .flex()
                        .px(dp(8.))
                        .pb(dp(4.))
                        .text_size(dp(12.))
                        .text_color(rgb(FADED))
                        .child(div().flex_1().child("Solid"))
                        .children(header.map(|h| {
                            div()
                                .w(dp(28.))
                                .flex()
                                .justify_end()
                                .child(math(h).text_size(dp(13.)))
                        })),
                )
                .children(
                    PlatonicGallery::metas()
                        .iter()
                        .enumerate()
                        .map(|(i, meta)| {
                            let active = selected == Some(i);
                            let chi =
                                meta.vertices as isize - meta.edges as isize + meta.faces as isize;
                            pressable(
                                ("solid", i),
                                listener(cx, move |app, cx| {
                                    app.solids.select(i);
                                    cx.notify();
                                }),
                            )
                            .flex()
                            .items_center()
                            .px(dp(8.))
                            .py(dp(6.))
                            .rounded(dp(6.))
                            .text_size(dp(13.))
                            .map(|d| {
                                if active {
                                    d.bg(rgb(DECK_RAISED)).border_color(rgb(BRASS))
                                } else {
                                    d.hover(|s| s.bg(rgb(DECK_RAISED)))
                                }
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap(dp(10.))
                                    .child(swatch(meta.color, 10.))
                                    .child(meta.name),
                            )
                            .children(
                                [
                                    meta.vertices as isize,
                                    meta.edges as isize,
                                    meta.faces as isize,
                                    chi,
                                ]
                                .into_iter()
                                .enumerate()
                                .map(|(col, n)| {
                                    div()
                                        .w(dp(28.))
                                        .flex()
                                        .justify_end()
                                        .text_color(rgb(if col == 3 { BRASS } else { PAPER }))
                                        .child(n.to_string())
                                }),
                            )
                        }),
                ),
        )
        .child(toggle_row(
            "toggle-explode",
            "Explode faces",
            Some("X"),
            app.solids.exploded,
            listener(cx, |app, cx| {
                app.solids.toggle_explode();
                cx.notify();
            }),
        ))
}

fn hint(text: &'static str) -> Div {
    div().text_size(dp(12.)).text_color(rgb(FADED)).child(text)
}

fn view_panel(app: &LabApp, cx: &mut Context<LabApp>) -> Div {
    let vp = &app.viewport;
    let cam = vp.camera;
    let projections = [
        (Projection::Perspective, "Perspective"),
        (Projection::Orthographic, "Orthographic"),
    ]
    .into_iter()
    .map(|(p, label)| {
        (
            ElementId::from(label),
            SharedString::from(label),
            cam.projection == p,
            listener(cx, move |app, cx| {
                if app.viewport.camera.projection != p {
                    app.viewport.toggle_projection();
                }
                cx.notify();
            }),
        )
    })
    .collect();

    let presets = [
        (PresetView::Front, "Front", "1", "view-front"),
        (PresetView::Right, "Right", "2", "view-right"),
        (PresetView::Top, "Top", "3", "view-top"),
        (PresetView::Isometric, "Iso", "7", "view-iso"),
    ];

    section("View")
        .child(toggle_row(
            "toggle-grid",
            "Ground grid",
            Some("G"),
            vp.show_grid,
            listener(cx, |app, cx| {
                app.viewport.toggle_grid();
                cx.notify();
            }),
        ))
        .child(toggle_row(
            "toggle-axes",
            "World axes",
            None,
            vp.show_axes,
            listener(cx, |app, cx| {
                app.viewport.toggle_axes();
                cx.notify();
            }),
        ))
        .child(toggle_row(
            "toggle-wireframe",
            "Wireframe",
            Some("Z"),
            vp.wireframe,
            listener(cx, |app, cx| {
                app.viewport.toggle_wireframe();
                cx.notify();
            }),
        ))
        .child(toggle_row(
            "toggle-gyro",
            "Orientation gizmo",
            None,
            vp.show_gyroscope,
            listener(cx, |app, cx| {
                app.viewport.toggle_gyroscope();
                cx.notify();
            }),
        ))
        .child(div().pt(dp(6.)).child(segmented(projections)))
        .child(
            div()
                .flex()
                .gap(dp(4.))
                .pt(dp(4.))
                .children(presets.into_iter().map(|(view, label, key, id)| {
                    pressable(
                        id,
                        listener(cx, move |app, cx| {
                            app.viewport.snap_to(view);
                            cx.notify();
                        }),
                    )
                    .flex_1()
                    .flex()
                    .justify_center()
                    .items_baseline()
                    .gap(dp(5.))
                    .py(dp(4.))
                    .rounded(dp(6.))
                    .border_color(rgb(RULE))
                    .text_size(dp(12.5))
                    .hover(|s| s.bg(rgb(DECK_RAISED)))
                    .child(label)
                    .child(div().text_size(dp(10.5)).text_color(rgb(FADED)).child(key))
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(dp(6.))
                .child(
                    div()
                        .text_size(dp(12.))
                        .text_color(rgb(FADED))
                        .child(format!(
                            "Yaw {}°  Pitch {}°",
                            cam.yaw_degrees(),
                            cam.pitch_degrees()
                        ))
                        .child(format!("Distance {:.1}", cam.distance)),
                )
                .child(chip(
                    "reset-view",
                    "Reset",
                    Some("R"),
                    listener(cx, |app, cx| app.reset_view(cx)),
                )),
        )
        .child(hint("Drag to orbit. Shift-drag to pan. Scroll to zoom."))
}

fn camera_panel(app: &LabApp, cx: &mut Context<LabApp>) -> Div {
    let nav = app.viewport.nav;
    let modes = [NavMode::Orbit, NavMode::Fly]
        .into_iter()
        .map(|mode| {
            (
                ElementId::from(("nav", mode as usize)),
                SharedString::from(mode.label()),
                nav == mode,
                listener(cx, move |app, cx| {
                    if app.viewport.nav != mode {
                        app.viewport.toggle_nav_mode();
                    }
                    cx.notify();
                }),
            )
        })
        .collect();
    let about = match nav {
        NavMode::Orbit => "Circle a point of interest. Scroll zooms toward the cursor.",
        NavMode::Fly => "Move the eye itself. Drag turns your head, scroll zooms the lens.",
    };
    let turn = match nav {
        NavMode::Orbit => "Orbit",
        NavMode::Fly => "Look",
    };

    section("Camera")
        .child(
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .child(div().flex_1().child(segmented(modes)))
                .child(keycap("F")),
        )
        .child(hint(about))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(dp(5.))
                .pt(dp(4.))
                .child(legend(&["W", "A", "S", "D"], "Move"))
                .child(legend(&["Q", "E"], "Down, up"))
                .child(legend(&["←", "→", "↑", "↓"], turn))
                .child(legend(&["−", "="], "Zoom"))
                .child(legend(&["Shift"], "Hold to go faster")),
        )
}

/// A row of keycaps and what they do.
fn legend(keys: &[&'static str], what: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(dp(10.))
        .child(
            div()
                .w(dp(104.))
                .flex()
                .gap(dp(3.))
                .children(keys.iter().map(|k| keycap(k))),
        )
        .child(div().text_size(dp(12.)).text_color(rgb(FADED)).child(what))
}

fn lens_panel(app: &LabApp, cx: &mut Context<LabApp>) -> Div {
    let current = app.viewport.camera.lens;
    section("Lens")
        .child(div().flex().flex_wrap().gap(dp(4.)).children(
            LensFilter::ALL.into_iter().enumerate().map(|(i, lens)| {
                let active = current == lens;
                pressable(
                    ("lens", i),
                    listener(cx, move |app, cx| {
                        app.viewport.camera.lens = lens;
                        cx.notify();
                    }),
                )
                .w(relative(0.31))
                .flex()
                .justify_center()
                .py(dp(4.))
                .rounded(dp(6.))
                .text_size(dp(12.5))
                .map(|d| {
                    if active {
                        d.bg(rgb(BRASS))
                            .text_color(rgb(INK))
                            .font_weight(FontWeight::BOLD)
                    } else {
                        d.border_color(rgb(RULE))
                            .text_color(rgb(FADED))
                            .hover(|s| s.bg(rgb(DECK_RAISED)).text_color(rgb(PAPER)))
                    }
                })
                .child(lens.label())
            }),
        ))
        .child(
            div()
                .flex()
                .justify_between()
                .child(hint("Cycle through them"))
                .child(keycap("V")),
        )
        .child(toggle_row(
            "toggle-reticle",
            "Reticle",
            Some("C"),
            app.viewport.show_reticle,
            listener(cx, |app, cx| {
                app.viewport.toggle_reticle();
                cx.notify();
            }),
        ))
}
