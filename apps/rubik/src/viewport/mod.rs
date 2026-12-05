pub(crate) mod affine;
mod render;
pub(crate) use render::sticker_color;

use gpui::{
    Context, CursorStyle, FocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Window, canvas, div, prelude::*, rgb,
};
use gwa_ui::dp;

use crate::{
    RubikApp,
    controls::shortcuts,
    cube::{Turn, playback::AnimatedTurn},
};

use self::affine::Affine;

const INITIAL_YAW: f64 = -0.58;
const INITIAL_PITCH: f64 = 0.43;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Highlights {
    pub(crate) affected: [bool; 26],
    pub(crate) turn: Option<Turn>,
}

#[derive(Clone, Copy, PartialEq)]
struct Pose {
    affine: Affine,
    yaw: f64,
    pitch: f64,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            affine: Affine::default(),
            yaw: INITIAL_YAW,
            pitch: INITIAL_PITCH,
        }
    }
}

pub(crate) struct Viewport {
    focus: FocusHandle,
    pose: Pose,
    drag_position: Option<Point<Pixels>>,
}

impl Viewport {
    pub(crate) fn new(cx: &mut Context<RubikApp>) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            pose: Pose::default(),
            drag_position: None,
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<RubikApp>) {
        self.focus.focus(window, cx);
    }

    pub(crate) fn apply(&mut self, affine: Affine) {
        self.pose.affine = affine;
    }

    pub(crate) fn reset(&mut self) {
        self.pose = Pose::default();
        self.drag_position = None;
    }

    fn drag(&mut self, event: &MouseMoveEvent) -> bool {
        if !event.dragging() {
            self.drag_position = None;
            return false;
        }
        let Some(previous) = self.drag_position else {
            return false;
        };
        self.drag_position = Some(event.position);
        let delta = event.position - previous;
        self.pose.yaw = (self.pose.yaw + f64::from(f32::from(delta.x)) * 0.009)
            .rem_euclid(std::f64::consts::TAU);
        self.pose.pitch =
            (self.pose.pitch + f64::from(f32::from(delta.y)) * 0.009).clamp(-1.55, 1.55);
        event.position != previous
    }
}

pub(crate) fn element(
    app: &RubikApp,
    animation: Option<AnimatedTurn>,
    cx: &mut Context<RubikApp>,
) -> impl IntoElement {
    let pose = app.viewport.pose;
    let cube = app.playback.cube.clone();
    let highlighted = app.highlights(animation);
    let dragging = app.viewport.drag_position.is_some();

    div()
        .id("viewport")
        .debug_selector(|| "viewport".into())
        .track_focus(&app.viewport.focus)
        .size_full()
        .min_w_0()
        .overflow_hidden()
        .rounded(dp(14.))
        .border_1()
        .border_color(rgb(0x283345))
        .focus_visible(|style| style.border_color(rgb(0xa397ff)))
        .bg(rgb(0x161f2e))
        .cursor(if dragging {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|app, event: &MouseDownEvent, window, cx| {
                app.viewport.focus(window, cx);
                app.viewport.drag_position = Some(event.position);
                cx.notify();
            }),
        )
        .on_mouse_move(cx.listener(|app, event, _, cx| {
            if app.viewport.drag(event) {
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(end_drag))
        .on_mouse_up_out(MouseButton::Left, cx.listener(end_drag))
        .on_key_down(cx.listener(shortcuts::viewport_key))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    render::paint(&cube, pose, animation, highlighted, bounds, window);
                },
            )
            .size_full(),
        )
}

fn end_drag(app: &mut RubikApp, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<RubikApp>) {
    if app.viewport.drag_position.take().is_some() {
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, point, px, size};

    use crate::{bind_keys, cube::Cube};

    use super::*;

    #[gpui::test]
    fn pointer_orbit_and_view_reset_leave_the_puzzle_untouched(cx: &mut TestAppContext) {
        cx.update(bind_keys);
        let (app, window) = cx.add_window_view(RubikApp::new);
        window.simulate_resize(size(px(1180.), px(780.)));
        window.run_until_parked();
        let start = window.debug_bounds("viewport").unwrap().center();
        let end = start + point(px(95.), px(32.));
        window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        window.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        window.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        window.run_until_parked();
        window.update(|_, cx| {
            let view = app.read(cx);
            assert!(view.viewport.pose != Pose::default());
            assert_eq!(view.playback.cube, Cube::default());
        });
        let reset = window.debug_bounds("reset-view").unwrap().center();
        window.simulate_click(reset, Modifiers::default());
        window.run_until_parked();
        window.update(|_, cx| {
            let view = app.read(cx);
            assert!(view.viewport.pose == Pose::default());
            assert_eq!(view.playback.cube, Cube::default());
        });
    }
}
