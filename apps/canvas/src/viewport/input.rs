//! Gesture routing and pointer ownership for any [`CanvasHost`] view.

use gpui::{
    App, Bounds, Hitbox, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, PinchEvent, Pixels, ScrollEvent, TouchPhase, WeakEntity, Window, px,
};

use super::{
    CanvasHost,
    camera::{WorldPoint, viewport_center},
};

/// Logical pixels moved per discrete mouse-wheel line step.
pub const LINE_SCROLL_STEP: f32 = 32.0;

/// Exponential zoom sensitivity per logical pixel of modified wheel delta.
pub const WHEEL_ZOOM_SENSITIVITY: f64 = 0.004;

fn is_zoom_modifier(modifiers: Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.platform
    } else {
        modifiers.control
    }
}

pub fn register_handlers<V: CanvasHost>(
    view: WeakEntity<V>,
    bounds: Bounds<Pixels>,
    hitbox: Hitbox,
    window: &mut Window,
) {
    let center = viewport_center(bounds);

    // Mouse down: middle button starts pan drag; left button dispatches a canvas click.
    {
        let view = view.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            if !hitbox.is_hovered(window) {
                clear_hover(&view, cx);
                return;
            }

            match event.button {
                MouseButton::Middle => {
                    _ = view.update(cx, |host, cx| {
                        host.focus_canvas(window, cx);
                        if host.primary_active() {
                            host.primary_end(None);
                        }
                        host.viewport_mut().drag_anchor = Some(event.position);
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
                MouseButton::Left => {
                    _ = view.update(cx, |host, cx| {
                        if host.viewport().is_dragging() {
                            return;
                        }
                        host.focus_canvas(window, cx);
                        let world = host
                            .viewport()
                            .camera
                            .window_to_world(event.position, center);
                        host.viewport_mut().hover_position = Some(event.position);
                        host.on_canvas_click(world, window, cx);
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
                _ => {}
            }
        });
    }

    // Once a host owns a press, route motion and release before controls under
    // the pointer can consume them. Ordinary hover stays in the bubble phase.
    {
        let view = view.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.capture()
                || !view
                    .read_with(cx, |host, _| host.primary_active())
                    .unwrap_or(false)
            {
                return;
            }
            let hovered = hitbox.is_hovered(window);
            _ = view.update(cx, |host, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    host.primary_move(event.position);
                } else {
                    host.primary_end(None);
                }
                host.viewport_mut().hover_position = hovered.then_some(event.position);
                cx.notify();
            });
            window.refresh();
            cx.stop_propagation();
        });
    }

    // Mouse move: pan during middle-button drag, or update hover preview position.
    {
        let view = view.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            let hovered = hitbox.is_hovered(window);
            let mut consumed = false;
            _ = view.update(cx, |host, cx| {
                if let Some(last) = host.viewport().drag_anchor {
                    if event.pressed_button == Some(MouseButton::Middle) {
                        let dx = f64::from(f32::from(event.position.x - last.x));
                        let dy = f64::from(f32::from(event.position.y - last.y));
                        host.viewport_mut().camera.pan_by(WorldPoint::new(dx, dy));
                        host.viewport_mut().drag_anchor = Some(event.position);
                        consumed = true;
                        cx.notify();
                    } else {
                        // Drag lost (e.g. button released outside the window).
                        host.viewport_mut().drag_anchor = None;
                        host.viewport_mut().hover_position = hovered.then_some(event.position);
                        cx.notify();
                    }
                    return;
                }

                let next_hover = hovered.then_some(event.position);
                if host.viewport().hover_position != next_hover {
                    host.viewport_mut().hover_position = next_hover;
                    if host.wants_hover_preview() || host.viewport().show_reticle {
                        cx.notify();
                    }
                }
            });
            if consumed {
                cx.stop_propagation();
            }
        });
    }

    // Mouse up: end a captured drag even when released outside the canvas.
    {
        let view = view.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if !(phase.capture() && event.button == MouseButton::Left
                || phase.bubble() && event.button == MouseButton::Middle)
            {
                return;
            }
            let hovered = hitbox.is_hovered(window);
            let mut consumed = false;
            _ = view.update(cx, |host, cx| {
                if event.button == MouseButton::Left {
                    if !host.primary_active() {
                        return;
                    }
                    host.primary_end(Some(event.position));
                } else if host.viewport_mut().drag_anchor.take().is_none() {
                    return;
                }
                host.viewport_mut().hover_position = hovered.then_some(event.position);
                consumed = true;
                cx.notify();
            });
            if consumed {
                cx.stop_propagation();
            }
        });
    }

    // Mouse exit: clear hover preview when pointer leaves the window.
    {
        let view = view.clone();
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase.bubble() {
                _ = view.update(cx, |host, cx| {
                    if host.primary_active() {
                        host.primary_end(None);
                        cx.notify();
                    }
                });
                clear_hover(&view, cx);
            }
        });
    }

    // Scroll wheel / two-finger scroll: pan, or zoom around pointer with Ctrl/Cmd.
    {
        let view = view.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if !phase.bubble() || !hitbox.is_hovered(window) {
                return;
            }
            let delta = event.delta.pixel_delta(px(LINE_SCROLL_STEP));
            let zoom_mod = is_zoom_modifier(event.modifiers);
            _ = view.update(cx, |host, cx| {
                if zoom_mod {
                    let dy = f64::from(f32::from(delta.y));
                    if dy != 0.0 {
                        let factor = (dy * WHEEL_ZOOM_SENSITIVITY).exp();
                        host.viewport_mut()
                            .camera
                            .zoom_at(event.position, center, factor);
                    }
                } else {
                    let dx = f64::from(f32::from(delta.x));
                    let dy = f64::from(f32::from(delta.y));
                    host.viewport_mut().camera.pan_by(WorldPoint::new(dx, dy));
                }
                host.viewport_mut().hover_position = Some(event.position);
                cx.notify();
            });
            cx.stop_propagation();
        });
    }

    // Trackpad pinch: zoom around gesture center using the same camera operation.
    {
        window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
            if !phase.bubble() || !hitbox.is_hovered(window) {
                return;
            }
            if matches!(event.phase, TouchPhase::Moved | TouchPhase::Started) && event.delta != 0.0
            {
                let factor = f64::from(event.delta).exp();
                _ = view.update(cx, |host, cx| {
                    host.viewport_mut()
                        .camera
                        .zoom_at(event.position, center, factor);
                    host.viewport_mut().hover_position = Some(event.position);
                    cx.notify();
                });
                cx.stop_propagation();
            }
        });
    }
}

fn clear_hover<V: CanvasHost>(view: &WeakEntity<V>, cx: &mut App) {
    _ = view.update(cx, |host, cx| {
        if host.viewport_mut().hover_position.take().is_some()
            && (host.wants_hover_preview() || host.viewport().show_reticle)
        {
            cx.notify();
        }
    });
}
