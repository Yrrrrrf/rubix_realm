//! Keyboard navigation and the viewport's own actions.
//!
//! Hosts call [`bind_viewport_keys`] once at startup and wrap their root element with
//! [`viewport_input`]. Movement keys are *held*, so they are read as raw key down/up
//! events and integrated every frame; one-shot toggles are ordinary actions.

use std::time::Instant;

use gpui::{
    App, Context, InteractiveElement, KeyBinding, KeyDownEvent, KeyUpEvent, Keystroke,
    ModifiersChangedEvent, Window, actions,
};

use super::{Canvas3DHost, Viewport3D, camera::PresetView};
use crate::math::Vec3;

actions!(
    viewport,
    [
        ResetView,
        ToggleGrid,
        ToggleWireframe,
        ToggleProjection,
        ToggleNavMode,
        CycleLens,
        ToggleReticle,
        ViewFront,
        ViewRight,
        ViewTop,
        ViewIso
    ]
);

/// How the camera answers to dragging, scrolling and the movement keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavMode {
    /// Circle a point of interest. Movement keys slide that point along the ground;
    /// scrolling moves closer to whatever is under the cursor.
    #[default]
    Orbit,
    /// Move the eye itself. Dragging turns your head; scrolling zooms the lens.
    Fly,
}

impl NavMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Orbit => "Orbit",
            Self::Fly => "Fly",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Orbit => Self::Fly,
            Self::Fly => Self::Orbit,
        }
    }
}

/// One movement intent, as a bit in [`HeldKeys`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Forward,
    Back,
    Left,
    Right,
    Up,
    Down,
    TurnLeft,
    TurnRight,
    TurnUp,
    TurnDown,
    ZoomIn,
    ZoomOut,
}

impl Move {
    /// The key layout, shared by every host.
    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "w" => Self::Forward,
            "s" => Self::Back,
            "a" => Self::Left,
            "d" => Self::Right,
            "e" => Self::Up,
            "q" => Self::Down,
            "left" => Self::TurnLeft,
            "right" => Self::TurnRight,
            "up" => Self::TurnUp,
            "down" => Self::TurnDown,
            "=" | "+" => Self::ZoomIn,
            "-" => Self::ZoomOut,
            _ => return None,
        })
    }

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// Which movement keys are down right now, plus Shift for speed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldKeys {
    bits: u16,
    pub boost: bool,
}

impl HeldKeys {
    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }

    pub fn contains(&self, m: Move) -> bool {
        self.bits & m.bit() != 0
    }

    pub fn press(&mut self, m: Move) {
        self.bits |= m.bit();
    }

    pub fn release(&mut self, m: Move) {
        self.bits &= !m.bit();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// -1, 0 or +1 for a pair of opposing keys.
    fn axis(&self, neg: Move, pos: Move) -> f64 {
        f64::from(i8::from(self.contains(pos)) - i8::from(self.contains(neg)))
    }
}

const FLY_SPEED: f64 = 3.5;
const ORBIT_SPEED_PER_DISTANCE: f64 = 0.9;
const BOOST: f64 = 3.0;
const TURN_RATE: f64 = 1.7;
const ZOOM_RATE: f64 = 1.4;
const MAX_STEP: f64 = 0.05;

impl Viewport3D {
    /// Applies held keys for the time since the last tick. Returns true while
    /// something is held, so the caller keeps requesting frames.
    pub fn tick(&mut self, now: Instant) -> bool {
        if self.held.is_empty() || self.is_dragging() {
            self.last_tick = None;
            return !self.held.is_empty();
        }
        let dt = self
            .last_tick
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f64())
            .min(MAX_STEP);
        self.last_tick = Some(now);
        self.step_keys(dt);
        true
    }

    /// One integration step; public so tests can drive it without a clock.
    pub fn step_keys(&mut self, dt: f64) {
        let keys = self.held;
        let boost = if keys.boost { BOOST } else { 1.0 };
        let cam = &mut self.camera;

        let ahead = keys.axis(Move::Back, Move::Forward);
        let side = keys.axis(Move::Left, Move::Right);
        let lift = keys.axis(Move::Down, Move::Up);
        let (forward, speed) = match self.nav {
            NavMode::Orbit => (
                cam.forward_flat(),
                (cam.distance * ORBIT_SPEED_PER_DISTANCE).max(1.5),
            ),
            NavMode::Fly => (cam.forward(), FLY_SPEED),
        };
        let motion = forward * ahead + cam.right() * side + Vec3::Y * lift;
        if motion.length_sq() > 0.0 {
            cam.translate(motion.normalized() * (speed * boost * dt));
        }

        let yaw = -keys.axis(Move::TurnLeft, Move::TurnRight) * TURN_RATE * dt;
        let pitch = -keys.axis(Move::TurnDown, Move::TurnUp) * TURN_RATE * dt;
        if yaw != 0.0 || pitch != 0.0 {
            match self.nav {
                NavMode::Orbit => cam.rotate(yaw, pitch),
                NavMode::Fly => cam.turn_head(yaw, pitch),
            }
        }

        let zoom = keys.axis(Move::ZoomOut, Move::ZoomIn);
        if zoom != 0.0 {
            let factor = (zoom * ZOOM_RATE * dt).exp();
            match self.nav {
                NavMode::Orbit => cam.zoom(factor),
                NavMode::Fly => cam.zoom_fov(factor),
            }
        }
    }

    pub fn toggle_nav_mode(&mut self) {
        self.nav = self.nav.toggled();
        self.held.clear();
    }

    pub fn cycle_lens(&mut self) {
        self.camera.lens = self.camera.lens.next();
    }

    pub fn toggle_reticle(&mut self) {
        self.show_reticle = !self.show_reticle;
    }

    /// Records a key press. Returns true if the key steers the camera.
    pub fn key_down(&mut self, keystroke: &Keystroke) -> bool {
        let m = &keystroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return false;
        }
        self.held.boost = m.shift;
        match Move::from_key(&keystroke.key) {
            Some(mv) => {
                self.held.press(mv);
                true
            }
            None => false,
        }
    }

    pub fn key_up(&mut self, keystroke: &Keystroke) -> bool {
        self.held.boost = keystroke.modifiers.shift;
        match Move::from_key(&keystroke.key) {
            Some(mv) => {
                self.held.release(mv);
                true
            }
            None => false,
        }
    }
}

/// Binds the viewport keys inside `context`, the host's key context.
pub fn bind_viewport_keys(cx: &mut App, context: &'static str) {
    let ctx = Some(context);
    cx.bind_keys([
        KeyBinding::new("r", ResetView, ctx),
        KeyBinding::new("g", ToggleGrid, ctx),
        KeyBinding::new("z", ToggleWireframe, ctx),
        KeyBinding::new("p", ToggleProjection, ctx),
        KeyBinding::new("f", ToggleNavMode, ctx),
        KeyBinding::new("v", CycleLens, ctx),
        KeyBinding::new("c", ToggleReticle, ctx),
        KeyBinding::new("1", ViewFront, ctx),
        KeyBinding::new("2", ViewRight, ctx),
        KeyBinding::new("3", ViewTop, ctx),
        KeyBinding::new("7", ViewIso, ctx),
    ]);
}

/// Wires the viewport actions and held-key steering onto a host's root element.
/// The element must be on the focus path (the root is), so keys work anywhere in the app.
pub fn viewport_input<V, E>(element: E, cx: &mut Context<V>) -> E
where
    V: Canvas3DHost + gpui::Render,
    E: InteractiveElement,
{
    fn act<V: Canvas3DHost>(
        f: fn(&mut Viewport3D),
    ) -> impl Fn(&mut V, &mut Window, &mut Context<V>) {
        move |host, _, cx| {
            f(host.viewport_mut());
            cx.notify();
        }
    }
    macro_rules! on {
        ($el:expr, $action:ty, $f:expr) => {{
            let run = act::<V>($f);
            $el.on_action(cx.listener(move |host, _: &$action, window, cx| run(host, window, cx)))
        }};
    }

    let el = on!(element, ResetView, |vp| vp.reset_view());
    let el = on!(el, ToggleGrid, |vp| vp.toggle_grid());
    let el = on!(el, ToggleWireframe, |vp| vp.toggle_wireframe());
    let el = on!(el, ToggleProjection, |vp| vp.toggle_projection());
    let el = on!(el, ToggleNavMode, |vp| vp.toggle_nav_mode());
    let el = on!(el, CycleLens, |vp| vp.cycle_lens());
    let el = on!(el, ToggleReticle, |vp| vp.toggle_reticle());
    let el = on!(el, ViewFront, |vp| vp.snap_to(PresetView::Front));
    let el = on!(el, ViewRight, |vp| vp.snap_to(PresetView::Right));
    let el = on!(el, ViewTop, |vp| vp.snap_to(PresetView::Top));
    let el = on!(el, ViewIso, |vp| vp.snap_to(PresetView::Isometric));

    el.on_key_down(cx.listener(|host: &mut V, ev: &KeyDownEvent, _, cx| {
        if host.viewport_mut().key_down(&ev.keystroke) {
            cx.notify();
        }
    }))
    .on_key_up(cx.listener(|host: &mut V, ev: &KeyUpEvent, _, cx| {
        if host.viewport_mut().key_up(&ev.keystroke) {
            cx.notify();
        }
    }))
    .on_modifiers_changed(
        cx.listener(|host: &mut V, ev: &ModifiersChangedEvent, _, _| {
            host.viewport_mut().held.boost = ev.modifiers.shift;
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(vp: &mut Viewport3D, key: &'static str) {
        vp.key_down(&Keystroke::parse(key).unwrap());
    }

    #[test]
    fn w_moves_forward_along_the_ground_in_orbit_mode() {
        let mut vp = Viewport3D::default();
        let before = vp.camera.target;
        press(&mut vp, "w");
        vp.step_keys(0.5);
        let moved = vp.camera.target - before;
        assert!(moved.dot(vp.camera.forward_flat()) > 0.5);
        assert!(moved.y.abs() < 1e-9, "orbit movement stays level");
    }

    #[test]
    fn fly_mode_turns_around_the_eye() {
        let mut vp = Viewport3D::default();
        vp.toggle_nav_mode();
        let eye = vp.camera.eye();
        press(&mut vp, "left");
        vp.step_keys(0.3);
        assert!((vp.camera.eye() - eye).length() < 1e-9);
        assert!(vp.camera.yaw != Viewport3D::default().camera.yaw);
    }

    #[test]
    fn modified_keys_do_not_steer_and_release_stops() {
        let mut vp = Viewport3D::default();
        assert!(!vp.key_down(&Keystroke::parse("ctrl-w").unwrap()));
        assert!(vp.held.is_empty());
        press(&mut vp, "shift-w");
        assert!(vp.held.boost && vp.held.contains(Move::Forward));
        vp.key_up(&Keystroke::parse("w").unwrap());
        assert!(vp.held.is_empty());
    }

    #[test]
    fn zoom_keys_dolly_in_orbit_and_narrow_the_lens_in_fly() {
        let mut vp = Viewport3D::default();
        let d = vp.camera.distance;
        press(&mut vp, "=");
        vp.step_keys(0.5);
        assert!(vp.camera.distance < d);

        let mut vp = Viewport3D::default();
        vp.toggle_nav_mode();
        let fov = vp.camera.fov_y;
        press(&mut vp, "=");
        vp.step_keys(0.5);
        assert!(vp.camera.fov_y < fov);
    }
}
