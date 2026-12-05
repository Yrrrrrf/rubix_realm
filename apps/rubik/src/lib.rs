mod controls;
mod cube;
mod viewport;

use std::time::{Duration, Instant};

use gpui::{App, Context, FocusHandle, FontWeight, Task, Window, div, prelude::*, relative, rgb};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, Button, Zoomable, app_root, dp};

use controls::{Controls, shortcuts};
use cube::{
    Cube, Turn,
    playback::{AnimatedTurn, Playback},
    practice::Practice,
};
use viewport::{Highlights, Viewport};

pub struct RubikApp {
    zoom: Zoom,
    focus: FocusHandle,
    playback: Playback,
    practice: Option<Practice>,
    viewport: Viewport,
    controls: Controls,
    timer: Option<Task<()>>,
}

impl RubikApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let viewport = Viewport::new(cx);
        viewport.focus(window, cx);
        Self {
            zoom: Zoom::default(),
            focus: cx.focus_handle(),
            playback: Playback::default(),
            practice: None,
            viewport,
            controls: Controls::new(cx),
            timer: None,
        }
    }

    fn enqueue(&mut self, turns: impl IntoIterator<Item = Turn>, cx: &mut Context<Self>) {
        self.queue_playback(cx, |playback, now| playback.enqueue(turns, now));
    }

    fn queue_playback(
        &mut self,
        cx: &mut Context<Self>,
        enqueue: impl FnOnce(&mut Playback, Instant),
    ) {
        let was_idle = self.playback.pending() == 0;
        enqueue(&mut self.playback, cx.background_executor().now());
        if was_idle && self.playback.pending() > 0 {
            self.timer = Some(cx.spawn(async move |app, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    let now = cx.background_executor().now();
                    let result = app.update(cx, |app, cx| {
                        app.playback.advance(now);
                        cx.notify();
                        app.playback.pending() > 0
                    });
                    if !matches!(result, Ok(true)) {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        self.playback.advance(cx.background_executor().now());
        self.playback.stop();
        cx.notify();
    }

    fn reset_cube(&mut self, cx: &mut Context<Self>) {
        self.practice = None;
        self.replace_cube(Cube::default(), cx);
    }

    fn shuffle(&mut self, cx: &mut Context<Self>) {
        self.practice = None;
        self.replace_cube(Cube::scrambled(), cx);
    }

    fn replace_cube(&mut self, cube: Cube, cx: &mut Context<Self>) {
        self.timer = None;
        self.playback.replace_cube(cube);
        cx.notify();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        self.playback.undo();
        cx.notify();
    }

    fn highlights(&self, animation: Option<AnimatedTurn>) -> Option<Highlights> {
        self.playback
            .active_guidance()
            .map(|case| Highlights {
                affected: case.affected,
                turn: animation.map(|animation| animation.turn),
            })
            .or_else(|| {
                animation.map(|animation| {
                    let affected = self
                        .controls
                        .highlights(&self.playback)
                        .map_or([false; 26], |preview| preview.affected);
                    Highlights {
                        affected,
                        turn: Some(animation.turn),
                    }
                })
            })
            .or_else(|| self.controls.highlights(&self.playback))
    }
}

impl Zoomable for RubikApp {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}

impl Render for RubikApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = window.viewport_size();
        let screen_width = screen.width;
        let wide = screen_width >= dp(870.).to_pixels(window.rem_size());
        let browsing = self.controls.guided_panel();
        let pinned = wide || (browsing && screen.height >= dp(490.).to_pixels(window.rem_size()));
        let mut canvas_height = (screen_width * 0.79).min(dp(500.).to_pixels(window.rem_size()));
        if browsing {
            canvas_height = canvas_height.min(screen.height * 0.24);
        }
        let now = cx.background_executor().now();
        let animation = self.playback.animation(now);
        let solved = self.playback.cube.is_solved();
        let pending = self.playback.pending();
        let zoom = self.zoom.factor() * 100.;
        let state = if solved { "Solved" } else { "Mixed" };
        let live_moves = controls::live_moves(self);
        let status = animation.map_or_else(
            || "Ready".to_owned(),
            |animation| {
                if live_moves.is_some() {
                    format!("{pending} remaining")
                } else {
                    format!("Turning {} · {pending} remaining", animation.turn)
                }
            },
        );
        let zoom_text = || {
            div()
                .text_size(dp(12.))
                .text_color(rgb(0x536075))
                .child(format!("UI zoom {zoom:.0}%"))
        };
        let undo = |cx: &mut Context<Self>| {
            Button::new("undo", "Undo", cx.listener(|app, _, _, cx| app.undo(cx)))
                .disabled(!self.playback.can_undo())
        };

        let header = div()
            .flex()
            .flex_wrap()
            .flex_none()
            .items_center()
            .justify_between()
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
                            .child("Rubik’s Cube"),
                    )
                    .child(
                        div()
                            .text_size(dp(13.))
                            .text_color(rgb(0x536075))
                            .child("3 × 3 × 3"),
                    )
                    .child(
                        Button::new(
                            "solve-cube",
                            "Solve",
                            cx.listener(|app, _, _, cx| controls::solve(app, cx)),
                        )
                        .primary()
                        .disabled(pending > 0),
                    )
                    .when(!wide, |title| title.child(undo(cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(dp(10.))
                    .child(controls::tabs(self, cx))
                    .child(Button::new(
                        "shuffle",
                        "Shuffle",
                        cx.listener(|app, _, _, cx| app.shuffle(cx)),
                    ))
                    .when(wide, |header| header.child(undo(cx)).child(zoom_text())),
            );

        let scene = div().flex().flex_col().gap(dp(10.)).w_full().min_w_0().min_h_0()
            .when(wide, |scene| scene.flex_1())
            .child(div().flex().flex_wrap().justify_between().gap(dp(5.)).flex_none()
                .child(div().debug_selector(move || format!("cube-{pending}-{state}"))
                    .text_size(dp(13.)).font_weight(FontWeight::BOLD)
                    .text_color(rgb(if solved { 0x25664c } else { 0x536075 })).child(state))
                .child(div().flex().flex_wrap().items_center().gap(dp(8.))
                    .child(div().text_size(dp(13.)).text_color(rgb(0x536075)).child(status))
                    .when(!wide, |info| info.child(zoom_text()))))
            .children(live_moves)
            .child(div().min_w_0().w_full()
                .map(|container| if wide { container.flex_1().min_h_0() } else { container.h(canvas_height).flex_none() })
                .child(viewport::element(self, animation, cx)))
            .child(div().flex_none().text_size(dp(12.)).text_color(rgb(0x536075))
                .child(if browsing {
                    "Violet marks selected pieces. Gold marks the next or current turn."
                } else {
                    "Drag to orbit. With the viewport focused, use move keys. Hold Shift to reverse."
                }));

        let controls = div()
            .id("controls-scroll")
            .min_w_0()
            .min_h_0()
            .map(|side| {
                if wide {
                    side.w(dp(365.)).h_full().flex_none()
                } else if pinned {
                    side.w_full().flex_1()
                } else {
                    side.w_full().flex_none()
                }
            })
            .when(wide && !browsing, |side| side.overflow_y_scroll())
            .child(controls::element(self, pinned, cx));

        app_root(&self.focus, cx)
            .on_action(
                cx.listener(|app, _: &shortcuts::PlayAlgorithm, window, cx| {
                    controls::play(app, window, cx)
                }),
            )
            .on_action(cx.listener(|app, _: &shortcuts::ApplyMatrix, window, cx| {
                controls::apply_matrix(app, window, cx)
            }))
            .flex()
            .flex_col()
            .gap(dp(16.))
            .p(dp(20.))
            .bg(rgb(0xf1f4f8))
            .text_color(rgb(0x1a2433))
            .line_height(relative(1.35))
            .when(!pinned, |root| root.overflow_y_scroll())
            .child(header)
            .children(
                self.controls
                    .solve_error()
                    .filter(|_| !self.controls.browsing_algorithms())
                    .map(|message| {
                        div()
                            .text_size(dp(13.))
                            .text_color(rgb(0xa1273d))
                            .child(message.to_owned())
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap(dp(16.))
                    .min_w_0()
                    .when(!wide, |body| body.flex_col())
                    .map(|body| {
                        if pinned {
                            body.flex_1().min_h_0()
                        } else {
                            body.flex_none()
                        }
                    })
                    .child(scene)
                    .child(controls),
            )
    }
}

pub fn bind_keys(cx: &mut App) {
    gwa_ui::bind_keys(cx);
    shortcuts::bind_keys(cx);
}

pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "Rubik’s Cube",
            app_id: "dev.yrrrrrf.gwa.gpui.rubik",
            width: 1180.,
            height: 780.,
        },
        bind_keys,
        RubikApp::new,
    );
}
