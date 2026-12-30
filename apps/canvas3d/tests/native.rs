use gpui::{
    Entity, Modifiers, MouseButton, MouseMoveEvent, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, point, px, size,
};
use gwa_canvas3d::{
    Canvas3DApp, MAX_DISTANCE, MIN_DISTANCE, PresetView, Projection, Vec3, bind_keys,
    viewport::gyroscope,
};

fn app(cx: &mut TestAppContext) -> (Entity<Canvas3DApp>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, window) = cx.add_window_view(Canvas3DApp::new);
    window.simulate_resize(size(px(1180.), px(780.)));
    window.run_until_parked();
    (view, window)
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

#[gpui::test]
fn orbit_pan_and_scroll_zoom_update_camera_and_reset_restores(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("canvas-3d").unwrap();
    let start = bounds.center();
    let initial = view.read_with(window, |app, _| app.viewport.camera);

    // Left-drag orbits yaw and pitch.
    window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    move_mouse(
        window,
        point(start.x + px(90.0), start.y - px(40.0)),
        Some(MouseButton::Left),
    );
    window.simulate_mouse_up(
        point(start.x + px(90.0), start.y - px(40.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    window.run_until_parked();

    let orbited = view.read_with(window, |app, _| app.viewport.camera);
    assert!((orbited.yaw - initial.yaw).abs() > 0.2);
    assert!((orbited.pitch - initial.pitch).abs() > 0.1);

    // Shift + left-drag pans the target.
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    window.simulate_mouse_down(start, MouseButton::Left, shift);
    move_mouse(
        window,
        point(start.x + px(60.0), start.y + px(30.0)),
        Some(MouseButton::Left),
    );
    window.simulate_mouse_up(
        point(start.x + px(60.0), start.y + px(30.0)),
        MouseButton::Left,
        shift,
    );
    window.run_until_parked();

    let panned = view.read_with(window, |app, _| app.viewport.camera);
    assert!(panned.target.length() > 0.1);

    // Scroll wheel zooms within bounds.
    window.simulate_event(ScrollEvent {
        position: start,
        delta: ScrollDelta::Lines(point(0.0, 12.0)),
        modifiers: Modifiers::default(),
        ..Default::default()
    });
    window.run_until_parked();

    let zoomed = view.read_with(window, |app, _| app.viewport.camera);
    assert!(zoomed.distance < panned.distance);
    assert!((MIN_DISTANCE..=MAX_DISTANCE).contains(&zoomed.distance));

    // Pressing `r` resets view.
    window.simulate_keystrokes("r");
    window.run_until_parked();
    let reset = view.read_with(window, |app, _| app.viewport.camera);
    assert_eq!(reset, initial);
}

#[gpui::test]
fn clicking_gyroscope_axis_snaps_camera_orientation(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("canvas-3d").unwrap();
    let cam = view.read_with(window, |app, _| app.viewport.camera);

    // Locate the +Y handle on the gyroscope dial.
    let center = gyroscope::dial_center(bounds);
    let y_cam = cam.dir_to_camera(Vec3::Y);
    let top_handle = point(
        center.x + px((y_cam.x * 31.0) as f32),
        center.y - px((y_cam.y * 31.0) as f32),
    );

    window.simulate_click(top_handle, Modifiers::default());
    window.run_until_parked();

    let snapped = view.read_with(window, |app, _| app.viewport.camera);
    let (expected_yaw, expected_pitch) = PresetView::Top.angles();
    assert!((snapped.yaw - expected_yaw).abs() < 1e-6);
    assert!((snapped.pitch - expected_pitch).abs() < 1e-6);
}

#[gpui::test]
fn clicking_3d_object_selects_it_and_empty_space_clears_selection(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("canvas-3d").unwrap();

    // Project the center of the hero cube (object 0) and click it.
    let cube_screen = view.read_with(window, |app, _| {
        let obj = &app.objects[0];
        app.viewport
            .camera
            .project(obj.center, bounds)
            .expect("cube is visible")
            .0
    });
    window.simulate_click(cube_screen, Modifiers::default());
    window.run_until_parked();
    assert_eq!(view.read_with(window, |app, _| app.selected), Some(0));

    // Click empty corner far from any object to deselect.
    let empty = point(bounds.left() + px(24.0), bounds.top() + px(24.0));
    window.simulate_click(empty, Modifiers::default());
    window.run_until_parked();
    assert_eq!(view.read_with(window, |app, _| app.selected), None);
}

#[gpui::test]
fn keyboard_shortcuts_toggle_modes_and_snap_views(cx: &mut TestAppContext) {
    let (view, window) = app(cx);

    window.simulate_keystrokes("p");
    window.run_until_parked();
    assert_eq!(
        view.read_with(window, |app, _| app.viewport.camera.projection),
        Projection::Orthographic
    );

    window.simulate_keystrokes("z");
    window.run_until_parked();
    assert!(view.read_with(window, |app, _| app.viewport.wireframe));

    window.simulate_keystrokes("g");
    window.run_until_parked();
    assert!(!view.read_with(window, |app, _| app.viewport.show_grid));

    window.simulate_keystrokes("1");
    window.run_until_parked();
    let front = view.read_with(window, |app, _| app.viewport.camera);
    let (fy, fp) = PresetView::Front.angles();
    assert!((front.yaw - fy).abs() < 1e-6 && (front.pitch - fp).abs() < 1e-6);

    window.simulate_keystrokes("2");
    window.run_until_parked();
    let right = view.read_with(window, |app, _| app.viewport.camera);
    let (ry, rp) = PresetView::Right.angles();
    assert!((right.yaw - ry).abs() < 1e-6 && (right.pitch - rp).abs() < 1e-6);
}
