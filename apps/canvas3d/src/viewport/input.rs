//! Pointer and gesture routing for the 3D viewport and gyroscope gizmo.

use gpui::{
    Bounds, Hitbox, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels,
    Point, ScrollDelta, ScrollEvent, WeakEntity, Window,
};

use super::{Canvas3DHost, DragMode, Viewport3D, gyroscope, navigate::NavMode};

const CLICK_SLOP_PX: f32 = 4.0;
const SCROLL_ZOOM_PER_PX: f64 = 0.0022;
const SCROLL_LINE_PX: f64 = 24.0;

pub fn register_handlers<V: Canvas3DHost>(
    view: WeakEntity<V>,
    bounds: Bounds<Pixels>,
    hitbox: Hitbox,
    window: &mut Window,
) {
    // Mouse down: begin orbit, pan, or gyroscope press.
    window.on_mouse_event({
        let view = view.clone();
        let hitbox = hitbox.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if !phase.bubble() || !hitbox.is_hovered(window) {
                return;
            }
            let Some(entity) = view.upgrade() else { return };
            entity.update(cx, |host, cx| {
                host.focus_canvas(window, cx);
                let vp = host.viewport_mut();
                let gyro_hit = if vp.show_gyroscope {
                    gyroscope::hit_test(event.position, bounds, &vp.camera)
                } else {
                    None
                };

                let mode = match event.button {
                    MouseButton::Middle | MouseButton::Right => DragMode::Pan,
                    MouseButton::Left if event.modifiers.shift => DragMode::Pan,
                    MouseButton::Left => match gyro_hit {
                        Some(gyroscope::GyroHit::Axis(preset)) => DragMode::GyroAxis(preset),
                        _ => DragMode::Orbit,
                    },
                    _ => return,
                };

                vp.drag_mode = Some(mode);
                vp.drag_start = Some(event.position);
                vp.drag_last = Some(event.position);
                vp.drag_moved = false;
                cx.notify();
            });
            cx.stop_propagation();
        }
    });

    // Mouse move: update hover (gyroscope + ground cursor) or apply orbit/pan drag.
    window.on_mouse_event({
        let view = view.clone();
        let hitbox = hitbox.clone();
        move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            let Some(entity) = view.upgrade() else { return };
            let inside = hitbox.is_hovered(window);
            entity.update(cx, |host, cx| {
                let vp = host.viewport_mut();
                if let (Some(mode), Some(last)) = (vp.drag_mode, vp.drag_last) {
                    let dx = f64::from(f32::from(event.position.x - last.x));
                    let dy = f64::from(f32::from(event.position.y - last.y));
                    if let Some(start) = vp.drag_start
                        && distance_px(start, event.position) > CLICK_SLOP_PX
                    {
                        vp.drag_moved = true;
                    }
                    match mode {
                        DragMode::GyroAxis(_) => vp.camera.orbit(dx, dy),
                        DragMode::Orbit => match vp.nav {
                            NavMode::Orbit => vp.camera.orbit(dx, dy),
                            NavMode::Fly => vp.camera.look(dx, dy),
                        },
                        DragMode::Pan => vp.camera.pan(dx, dy, bounds),
                    }
                    vp.drag_last = Some(event.position);
                    vp.hover_position = None;
                    vp.gyro_hover = None;
                    cx.notify();
                    return;
                }

                let next_hover = inside.then_some(event.position);
                let next_gyro = next_hover
                    .filter(|_| vp.show_gyroscope)
                    .and_then(|pos| gyroscope::hit_test(pos, bounds, &vp.camera));

                if vp.hover_position != next_hover || vp.gyro_hover != next_gyro {
                    vp.hover_position = next_hover;
                    vp.gyro_hover = next_gyro;
                    cx.notify();
                }
            });
        }
    });

    // Mouse up: finish drag, or treat short press as gyroscope snap / 3D pick click.
    window.on_mouse_event({
        let view = view.clone();
        move |event: &MouseUpEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            let Some(entity) = view.upgrade() else { return };
            entity.update(cx, |host, cx| {
                let vp = host.viewport_mut();
                let Some(mode) = vp.drag_mode.take() else {
                    return;
                };
                let moved = vp.drag_moved;
                vp.drag_start = None;
                vp.drag_last = None;
                vp.drag_moved = false;

                if !moved {
                    match mode {
                        DragMode::GyroAxis(preset) => {
                            vp.camera.snap_to(preset);
                        }
                        DragMode::Orbit => {
                            let ray = vp.camera.screen_ray(event.position, bounds);
                            host.on_canvas_click(ray, window, cx);
                        }
                        DragMode::Pan => {}
                    }
                }
                cx.notify();
            });
        }
    });

    // Scroll wheel: dolly zoom in/out.
    window.on_mouse_event({
        let view = view.clone();
        let hitbox = hitbox.clone();
        move |event: &ScrollEvent, phase, window, cx| {
            if !phase.bubble() || !hitbox.is_hovered(window) {
                return;
            }
            let Some(entity) = view.upgrade() else { return };
            let dy = match event.delta {
                ScrollDelta::Pixels(delta) => f64::from(f32::from(delta.y)),
                ScrollDelta::Lines(delta) => f64::from(delta.y) * SCROLL_LINE_PX,
            };
            if dy.abs() < 1e-6 {
                return;
            }
            let factor = (dy * SCROLL_ZOOM_PER_PX).exp();
            let at = event.position;
            entity.update(cx, |host, cx| {
                zoom(host.viewport_mut(), factor, at, bounds);
                cx.notify();
            });
            cx.stop_propagation();
        }
    });

    // Trackpad pinch: zoom in/out.
    window.on_mouse_event({
        let view = view.clone();
        let hitbox = hitbox.clone();
        move |event: &PinchEvent, phase, window, cx| {
            if !phase.bubble() || !hitbox.is_hovered(window) {
                return;
            }
            let Some(entity) = view.upgrade() else { return };
            let factor = (f64::from(event.delta)).exp();
            let at = event.position;
            entity.update(cx, |host, cx| {
                zoom(host.viewport_mut(), factor, at, bounds);
                cx.notify();
            });
            cx.stop_propagation();
        }
    });
}

/// Orbit: move toward the ground point under the cursor. Fly: zoom the lens.
fn zoom(vp: &mut Viewport3D, factor: f64, at: Point<Pixels>, bounds: Bounds<Pixels>) {
    match vp.nav {
        NavMode::Orbit => {
            let anchor = vp.camera.screen_ray(at, bounds).intersect_ground();
            vp.camera.zoom_toward(factor, anchor);
        }
        NavMode::Fly => vp.camera.zoom_fov(factor),
    }
}

fn distance_px(a: Point<Pixels>, b: Point<Pixels>) -> f32 {
    let dx = f32::from(b.x - a.x);
    let dy = f32::from(b.y - a.y);
    (dx * dx + dy * dy).sqrt()
}
