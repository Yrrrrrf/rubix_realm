use gpui::{
    Entity, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseExitEvent, MouseMoveEvent, Pixels,
    Point, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size,
};
use gwa_bezier::{BezierApp, bind_keys, curve::Vertex};
use gwa_canvas::viewport_center;

fn app(cx: &mut TestAppContext) -> (Entity<BezierApp>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, window) = cx.add_window_view(BezierApp::new);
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

fn select_degree(window: &mut VisualTestContext, option: &'static str) {
    click_selector(window, "degree-selector");
    click_selector(window, option);
    assert!(window.debug_bounds("degree-options").is_none());
}

fn enter(window: &mut VisualTestContext) {
    window.simulate_keystrokes("enter");
    window.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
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

fn assert_world_close(a: Vertex, b: Vertex, eps: f64) {
    assert!(
        (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps,
        "expected {b:?}, got {a:?} (eps={eps})"
    );
}

#[gpui::test]
fn pan_and_zoom_mid_segment_preserves_world_points_and_commits_at_clicked_world(
    cx: &mut TestAppContext,
) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("drawing-canvas").unwrap();
    let center = viewport_center(bounds);

    let p0_win = bounds.origin + point(px(180.0), px(320.0));
    let p1_win = bounds.origin + point(px(320.0), px(140.0));
    window.simulate_click(p0_win, Modifiers::default());
    window.run_until_parked();
    window.simulate_click(p1_win, Modifiers::default());
    window.run_until_parked();

    let initial_draft: Vec<Vertex> = view.read_with(window, |app, _| {
        assert!(app.chain.ready_to_preview());
        app.chain.draft().to_vec()
    });

    // Middle-button drag hides preview while retaining the draft.
    let drag_start = bounds.center();
    window.simulate_mouse_down(drag_start, MouseButton::Middle, Modifiers::default());
    window.run_until_parked();
    let drag_end = drag_start + point(px(120.0), px(60.0));
    move_mouse(window, drag_end, Some(MouseButton::Middle));
    view.read_with(window, |app, _| {
        assert!(app.viewport.is_dragging());
        assert_eq!(app.viewport.preview_world(bounds), None);
        assert_eq!(app.chain.draft(), initial_draft.as_slice());
    });

    // Release middle button inside canvas: preview resumes at pointer in new view.
    window.simulate_mouse_up(drag_end, MouseButton::Middle, Modifiers::default());
    window.run_until_parked();
    view.read_with(window, |app, _| {
        assert!(!app.viewport.is_dragging());
        let expected = app.viewport.camera.window_to_world(drag_end, center);
        assert_world_close(app.viewport.preview_world(bounds).unwrap(), expected, 1e-6);
    });

    // Zoom with modified wheel while waiting for endpoint.
    window.simulate_event(ScrollEvent {
        position: drag_end,
        delta: ScrollDelta::Lines(point(0.0, 5.0)),
        modifiers: zoom_modifiers(),
        ..Default::default()
    });
    window.run_until_parked();

    // Pointer exit clears hover preview.
    window.simulate_event(MouseExitEvent {
        position: drag_end,
        ..Default::default()
    });
    window.run_until_parked();
    view.read_with(window, |app, _| {
        assert_eq!(app.viewport.preview_world(bounds), None);
    });

    // Commit directly from the click event.
    let commit_win = bounds.origin + point(px(620.0), px(260.0));
    let expected_commit_world = view.read_with(window, |app, _| {
        app.viewport.camera.window_to_world(commit_win, center)
    });
    window.simulate_click(commit_win, Modifiers::default());
    window.run_until_parked();

    view.read_with(window, |app, _| {
        assert_eq!(app.chain.segment_count(), 1);
        let segment = app.chain.segments().next().unwrap();
        assert_eq!(segment[0], initial_draft[0]);
        assert_eq!(segment[1], initial_draft[1]);
        assert_world_close(segment[2], expected_commit_world, 1e-6);
    });
}

#[gpui::test]
fn chain_quadratic_cubic_and_quintic_with_mid_segment_degree_changes(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("drawing-canvas").unwrap();
    let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));

    window.simulate_click(at(100., 300.), Modifiers::default());
    window.run_until_parked();
    window.simulate_click(at(200., 120.), Modifiers::default());
    window.run_until_parked();
    select_degree(window, "degree-option-3");
    assert!(window.debug_bounds("queued-point-count").is_some());

    window.simulate_click(at(340., 280.), Modifiers::default());
    window.run_until_parked();
    assert!(window.debug_bounds("queued-point-count").is_none());
    assert!(window.debug_bounds("curve-1-segments-3-points").is_some());

    window.simulate_click(at(520., 380.), Modifiers::default());
    window.run_until_parked();
    select_degree(window, "degree-option-5");
    assert!(window.debug_bounds("queued-point-count").is_some());
    window.simulate_click(at(660., 200.), Modifiers::default());
    window.run_until_parked();
    assert!(window.debug_bounds("curve-2-segments-5-points").is_some());

    for p in [
        at(720., 100.),
        at(780., 260.),
        at(840., 140.),
        at(920., 260.),
    ] {
        window.simulate_click(p, Modifiers::default());
        window.run_until_parked();
    }
    assert!(window.debug_bounds("curve-3-segments-9-points").is_some());

    view.read_with(window, |app, _| {
        let segs: Vec<&[Vertex]> = app.chain.segments().collect();
        assert_eq!(segs.len(), 3);
        assert_eq!((segs[0].len(), segs[1].len(), segs[2].len()), (3, 4, 6));
        for pair in segs.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let m = (a.len() - 1) as f64;
            let n = (b.len() - 1) as f64;
            let p = *a.last().unwrap();
            assert_eq!(p, b[0]);
            let prev_h = a[a.len() - 2];
            let next_h = b[1];
            let deriv_in = Vertex::new((p.x - prev_h.x) * m, (p.y - prev_h.y) * m);
            let deriv_out = Vertex::new((next_h.x - p.x) * n, (next_h.y - p.y) * n);
            assert_world_close(deriv_in, deriv_out, 1e-6);
        }
    });
}

#[gpui::test]
fn fit_drawing_and_reset_controls_work_independently(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let bounds = window.debug_bounds("drawing-canvas").unwrap();
    let center = viewport_center(bounds);

    for (x, y) in [(160.0, 260.0), (260.0, 120.0), (420.0, 240.0)] {
        window.simulate_click(bounds.origin + point(px(x), px(y)), Modifiers::default());
        window.run_until_parked();
    }

    // Pan offscreen.
    window.simulate_event(ScrollEvent {
        position: bounds.center(),
        delta: ScrollDelta::Pixels(point(px(3000.0), px(-2500.0))),
        ..Default::default()
    });
    window.run_until_parked();

    click_selector(window, "fit-drawing");
    view.read_with(window, |app, _| {
        let cam = app.viewport.camera;
        for seg in app.chain.segments() {
            for &pt in seg {
                let win = cam.world_to_window(pt, center);
                assert!(
                    bounds.contains(&win),
                    "expected fitted point {win:?} inside {bounds:?}"
                );
            }
        }
    });

    click_selector(window, "reset-view");
    assert!(window.debug_bounds("canvas-zoom-100").is_some());
    view.read_with(window, |app, _| {
        assert_eq!(app.viewport.camera.scale, 1.0);
        assert_eq!(app.viewport.camera.pan, Vertex::default());
        assert_eq!(app.chain.segment_count(), 1);
    });

    select_degree(window, "degree-option-3");
    window.simulate_event(ScrollEvent {
        position: bounds.center(),
        delta: ScrollDelta::Pixels(point(px(120.0), px(-80.0))),
        ..Default::default()
    });
    window.run_until_parked();
    click_selector(window, "reset-drawing");
    view.read_with(window, |app, _| {
        assert_eq!(app.chain.placed_count(), 0);
        assert_eq!(app.chain.selected_count(), 4);
        assert_world_close(app.viewport.camera.pan, Vertex::new(120.0, -80.0), 1e-4);
    });

    select_degree(window, "degree-option-4");
    assert!(window.debug_bounds("control-count-5").is_some());
    window.simulate_click(bounds.center(), Modifiers::default());
    window.run_until_parked();
    assert!(window.debug_bounds("curve-0-segments-1-points").is_some());
    window.simulate_keystrokes("c");
    window.run_until_parked();
    assert!(window.debug_bounds("curve-0-segments-0-points").is_some());
    assert!(window.debug_bounds("control-count-5").is_some());
}

#[gpui::test]
fn degree_menu_supports_keyboard_navigation_and_consumes_scroll(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let canvas_bounds = window.debug_bounds("drawing-canvas").unwrap();

    // Keyboard open, navigate, and select.
    window.simulate_keystrokes("tab");
    enter(window);
    assert!(window.debug_bounds("degree-options").is_some());
    window.simulate_keystrokes("down");
    window.run_until_parked();
    enter(window);
    assert!(window.debug_bounds("control-count-4").is_some());
    assert!(window.debug_bounds("degree-options").is_none());

    // Open menu and scroll over it: canvas camera must not change.
    click_selector(window, "degree-selector");
    let menu_bounds = window.debug_bounds("degree-options").unwrap();
    let initial_camera = view.read_with(window, |app, _| app.viewport.camera);

    window.simulate_event(ScrollEvent {
        position: menu_bounds.center(),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-120.0))),
        ..Default::default()
    });
    window.run_until_parked();

    view.read_with(window, |app, _| {
        assert_eq!(app.viewport.camera, initial_camera);
    });

    // Escape closes menu; returning the pointer to the canvas resumes scroll gestures.
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(window.debug_bounds("degree-options").is_none());

    move_mouse(window, canvas_bounds.center(), None);
    window.simulate_event(ScrollEvent {
        position: canvas_bounds.center(),
        delta: ScrollDelta::Pixels(point(px(45.0), px(-30.0))),
        ..Default::default()
    });
    window.run_until_parked();

    view.read_with(window, |app, _| {
        assert_world_close(app.viewport.camera.pan, Vertex::new(45.0, -30.0), 1e-4);
    });
}
