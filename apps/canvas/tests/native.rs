use gpui::{
    Entity, Modifiers, MouseButton, MouseMoveEvent, PinchEvent, Pixels, Point, ScrollDelta,
    ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, point, px, size,
};
use gwa_canvas::{
    CanvasApp, MAX_SCALE, MIN_SCALE, WorldPoint, bind_keys,
    viewport::{camera::viewport_center, input::LINE_SCROLL_STEP},
};

fn app(cx: &mut TestAppContext) -> (Entity<CanvasApp>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, window) = cx.add_window_view(CanvasApp::new);
    window.simulate_resize(size(px(1180.), px(780.)));
    window.run_until_parked();
    (view, window)
}

fn zoom_modifiers() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            platform: true,
            ..Default::default()
        }
    } else {
        Modifiers {
            control: true,
            ..Default::default()
        }
    }
}

fn click_selector(window: &mut VisualTestContext, selector: &'static str) {
    let position = window.debug_bounds(selector).unwrap().center();
    window.simulate_click(position, Modifiers::default());
    window.run_until_parked();
}

fn move_mouse(
    window: &mut VisualTestContext,
    position: Point<Pixels>,
    pressed: Option<MouseButton>,
) {
    window.simulate_event(MouseMoveEvent {
        position,
        pressed_button: pressed,
        ..Default::default()
    });
    window.run_until_parked();
}

fn assert_world_close(a: WorldPoint, b: WorldPoint, eps: f64) {
    assert!(
        (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps,
        "expected {b:?}, got {a:?} (eps={eps})"
    );
}

#[gpui::test]
fn zoom_with_wheel_and_pinch_keeps_grid_intersection_at_pointer(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("drawing-canvas").unwrap();
    let center = viewport_center(bounds);

    let intersection = WorldPoint::new(100.0, -50.0);
    let pointer = view.read_with(window, |app, _| {
        app.viewport.camera.world_to_window(intersection, center)
    });

    for delta_y in [4.0, 8.0, 40.0, 200.0, -6.0, -40.0, -400.0] {
        window.simulate_event(ScrollEvent {
            position: pointer,
            delta: ScrollDelta::Lines(point(0.0, delta_y)),
            modifiers: zoom_modifiers(),
            ..Default::default()
        });
        window.run_until_parked();

        let (camera, projected) = view.read_with(window, |app, _| {
            let cam = app.viewport.camera;
            (cam, cam.world_to_window_f64(intersection, center))
        });
        assert!((MIN_SCALE..=MAX_SCALE).contains(&camera.scale));
        assert_world_close(
            projected,
            WorldPoint::new(
                f64::from(f32::from(pointer.x)),
                f64::from(f32::from(pointer.y)),
            ),
            1e-4,
        );
    }

    window.simulate_event(PinchEvent {
        position: pointer,
        delta: 0.75,
        phase: TouchPhase::Moved,
        ..Default::default()
    });
    window.run_until_parked();
    let (scale_after_pinch, projected) = view.read_with(window, |app, _| {
        let cam = app.viewport.camera;
        (cam.scale, cam.world_to_window_f64(intersection, center))
    });
    assert!(scale_after_pinch > MIN_SCALE);
    assert_world_close(
        projected,
        WorldPoint::new(
            f64::from(f32::from(pointer.x)),
            f64::from(f32::from(pointer.y)),
        ),
        1e-4,
    );
}

#[gpui::test]
fn pan_with_middle_drag_and_scroll_and_reset_view(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("drawing-canvas").unwrap();
    let start = bounds.center();

    window.simulate_mouse_down(start, MouseButton::Middle, Modifiers::default());
    window.run_until_parked();
    let dragged_to = start + point(px(80.0), px(-45.0));
    move_mouse(window, dragged_to, Some(MouseButton::Middle));
    window.simulate_mouse_up(
        point(px(5.0), px(5.0)),
        MouseButton::Middle,
        Modifiers::default(),
    );
    window.run_until_parked();

    view.read_with(window, |app, _| {
        assert!(!app.viewport.is_dragging());
        assert_world_close(app.viewport.camera.pan, WorldPoint::new(80.0, -45.0), 1e-4);
    });

    window.simulate_event(ScrollEvent {
        position: start,
        delta: ScrollDelta::Pixels(point(px(-20.0), px(35.0))),
        ..Default::default()
    });
    window.run_until_parked();

    window.simulate_event(ScrollEvent {
        position: start,
        delta: ScrollDelta::Lines(point(1.5, -2.0)),
        ..Default::default()
    });
    window.run_until_parked();

    let expected_pan = WorldPoint::new(
        80.0 - 20.0 + 1.5 * f64::from(LINE_SCROLL_STEP),
        -45.0 + 35.0 - 2.0 * f64::from(LINE_SCROLL_STEP),
    );
    view.read_with(window, |app, _| {
        assert_world_close(app.viewport.camera.pan, expected_pan, 1e-4);
    });

    click_selector(window, "reset-view");
    assert!(window.debug_bounds("canvas-zoom-100").is_some());
    view.read_with(window, |app, _| {
        assert_eq!(app.viewport.camera.scale, 1.0);
        assert_eq!(app.viewport.camera.pan, WorldPoint::default());
    });
}

#[gpui::test]
fn shared_ui_zoom_is_independent_of_canvas_zoom(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let baseline = window.debug_bounds("reset-view").unwrap().size.height;
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };

    window.simulate_keystrokes(&format!("{modifier}-="));
    window.run_until_parked();
    assert!(window.debug_bounds("reset-view").unwrap().size.height > baseline);
    view.read_with(window, |app, _| {
        assert_eq!(app.viewport.camera.scale, 1.0);
    });

    window.simulate_keystrokes(&format!("{modifier}-0"));
    window.run_until_parked();
    assert_eq!(
        window.debug_bounds("reset-view").unwrap().size.height,
        baseline
    );
}

#[gpui::test]
fn grid_and_reticle_toggles_work(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("drawing-canvas").unwrap();

    // Default: grid and reticle are on.
    view.read_with(window, |app, _| {
        assert!(app.viewport.show_grid);
        assert!(app.viewport.show_reticle);
    });

    // Toggle grid off and back on.
    click_selector(window, "toggle-grid");
    view.read_with(window, |app, _| assert!(!app.viewport.show_grid));
    click_selector(window, "toggle-grid");
    view.read_with(window, |app, _| assert!(app.viewport.show_grid));

    // Toggle reticle off and back on; hover updates reticle position.
    click_selector(window, "toggle-reticle");
    view.read_with(window, |app, _| assert!(!app.viewport.show_reticle));
    click_selector(window, "toggle-reticle");
    view.read_with(window, |app, _| assert!(app.viewport.show_reticle));

    let hover = bounds.origin + point(px(240.0), px(180.0));
    move_mouse(window, hover, None);
    view.read_with(window, |app, _| {
        assert_eq!(app.viewport.hover_position, Some(hover));
    });
}
