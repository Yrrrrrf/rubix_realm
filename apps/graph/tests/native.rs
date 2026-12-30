use gpui::{
    Entity, Modifiers, MouseButton, MouseMoveEvent, TestAppContext, VisualTestContext, point, px,
    size,
};
use gwa_canvas::{CanvasHost, viewport_center};
use gwa_graph::{GraphApp, bind_keys};

fn app(cx: &mut TestAppContext) -> (Entity<GraphApp>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, window) = cx.add_window_view(GraphApp::new);
    window.simulate_resize(size(px(1280.), px(840.)));
    window.run_until_parked();
    click(window, "pause");
    click(window, "fit");
    (view, window)
}
fn click(window: &mut VisualTestContext, id: &'static str) {
    let point = window.debug_bounds(id).unwrap().center();
    window.simulate_click(point, Modifiers::default());
    window.run_until_parked();
}

#[gpui::test]
fn search_and_neighborhood_restore_the_global_camera(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    window.simulate_keystrokes("/");
    window.simulate_input("caNvas");
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    let (global, total) = view.read_with(window, |app, _| {
        assert_eq!(app.selected_label(), Some("Canvas"));
        (app.viewport.camera, app.visible_count())
    });
    click(window, "local");
    let one = view.read_with(window, |app, _| app.visible_count());
    assert!(one > 1 && one < total);
    click(window, "depth-2");
    assert!(one < view.read_with(window, |app, _| app.visible_count()));
    click(window, "global");
    view.read_with(window, |app, _| {
        assert_eq!(app.viewport.camera, global);
        assert_eq!(app.visible_count(), total);
    });
}

#[gpui::test]
fn click_slop_and_drag_use_screen_pixels(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let center = viewport_center(window.debug_bounds("drawing-canvas").unwrap());
    let (camera, orig) = view.read_with(window, |app, _| {
        (app.viewport.camera, app.node_position("GPUI").unwrap())
    });
    let start = camera.world_to_window(orig, center);
    let left = MouseButton::Left;
    window.simulate_mouse_down(start, left, Modifiers::default());
    window.simulate_mouse_up(start + point(px(2.), px(0.)), left, Modifiers::default());
    window.run_until_parked();
    view.read_with(window, |app, _| {
        assert_eq!(app.selected_label(), Some("GPUI"));
        assert_eq!(app.node_position("GPUI"), Some(orig));
    });
    click(window, "pin");
    let end = start + point(px(40.), px(-20.));
    window.simulate_mouse_down(start, left, Modifiers::default());
    window.simulate_event(MouseMoveEvent {
        position: end,
        pressed_button: Some(left),
        ..Default::default()
    });
    window.simulate_mouse_up(end, left, Modifiers::default());
    window.run_until_parked();
    click(window, "reheat");
    view.read_with(window, |app, _| {
        let pos = app.node_position("GPUI").unwrap();
        assert!(((pos.x - orig.x) * camera.scale - 40.).abs() < 0.001);
        assert!(((pos.y - orig.y) * camera.scale + 20.).abs() < 0.001);
        assert_eq!(app.viewport.camera, camera);
        assert!(!app.primary_active());
    });
}

#[gpui::test]
fn background_drag_and_cancel_do_not_move_nodes(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let start = window.debug_bounds("drawing-canvas").unwrap().origin + point(px(10.), px(10.));
    let (camera, orig) = view.read_with(window, |app, _| {
        (app.viewport.camera, app.node_position("Canvas"))
    });
    window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    window.simulate_event(MouseMoveEvent {
        position: start + point(px(25.), px(20.)),
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    view.read_with(window, |app, _| {
        assert!(!app.primary_active());
        assert_eq!(app.node_position("Canvas"), orig);
        assert!((app.viewport.camera.pan.x - camera.pan.x - 25.).abs() < 0.001);
    });
}

#[gpui::test]
fn open_markdown_and_return_to_demo(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    click(window, "open-folder");
    window.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files);
        Some(vec![
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notes"),
        ])
    });
    window.run_until_parked();
    view.read_with(window, |app, _| {
        assert_eq!(app.visible_count(), 3);
        assert!(app.node_position("Physics").is_some());
    });
    click(window, "search");
    window.simulate_input("Graph");
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert!(view.read_with(window, |app, _| app.selected_label() == Some("Graph")));
    click(window, "demo");
    assert_eq!(view.read_with(window, |app, _| app.visible_count()), 54);
}

#[gpui::test]
fn selected_node_tracks_pointer_while_neighbors_move_before_release(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    let center = viewport_center(window.debug_bounds("drawing-canvas").unwrap());
    let (camera, orig) = view.read_with(window, |app, _| {
        (app.viewport.camera, app.node_position("Canvas").unwrap())
    });
    let start = camera.world_to_window(orig, center);
    window.simulate_click(start, Modifiers::default());
    click(window, "reheat");
    window.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    for dx in [10., 30., 50.] {
        let neighbor = view.read_with(window, |app, _| app.node_position("Camera"));
        // Start the worker and deliver another pointer sample before it can return.
        window.update(|w, cx| {
            assert!(w.simulate_next_frame(cx) > 0);
            w.dispatch_event(
                gpui::PlatformInput::MouseMove(MouseMoveEvent {
                    position: start + point(px(dx), px(0.)),
                    pressed_button: Some(MouseButton::Left),
                    ..Default::default()
                }),
                cx,
            );
        });
        window.run_until_parked();
        view.read_with(window, |app, _| {
            assert!(app.primary_active());
            assert_eq!(app.selected_label(), Some("Canvas"));
            let pos = app.node_position("Canvas").unwrap();
            assert!(((pos.x - orig.x) * camera.scale - f64::from(dx)).abs() < 0.001);
            assert_ne!(app.node_position("Camera"), neighbor);
        });
    }
    window.simulate_mouse_up(
        start + point(px(50.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
}

#[gpui::test]
fn scroll_depth_from_global_and_back_without_panning(cx: &mut TestAppContext) {
    use gpui::{ScrollDelta, ScrollEvent};
    let (view, window) = app(cx);
    window.simulate_keystrokes("/");
    window.simulate_input("Canvas");
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    let camera = view.read_with(window, |app, _| app.viewport.camera);
    let scroll = |window: &mut VisualTestContext, delta, expected| {
        let pos = window.debug_bounds("depth").unwrap().center();
        window.simulate_event(ScrollEvent {
            position: pos,
            delta,
            ..Default::default()
        });
        window.run_until_parked();
        view.read_with(window, |app, _| {
            assert_eq!(app.neighborhood_depth(), expected);
            assert_eq!(app.selected_label(), Some("Canvas"));
            app.visible_count()
        })
    };
    let pixels = |dy| ScrollDelta::Pixels(point(px(0.), px(dy)));
    let lines = |dy| ScrollDelta::Lines(point(0., dy));
    assert_eq!(scroll(window, pixels(20.), 0), 54);
    let one = scroll(window, pixels(20.), 1);
    let two = scroll(window, lines(1.), 2);
    let three = scroll(window, lines(1.), 3);
    assert!(one < two && two < three);
    assert_eq!(scroll(window, lines(1.), 3), three);
    assert_eq!(scroll(window, lines(-1.), 2), two);
    assert_eq!(scroll(window, lines(-1.), 1), one);
    assert_eq!(scroll(window, lines(-1.), 0), 54);
    assert_eq!(scroll(window, lines(-1.), 0), 54);
    assert_eq!(view.read_with(window, |app, _| app.viewport.camera), camera);
}
