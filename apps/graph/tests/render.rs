use gpui::{HeadlessAppContext, prelude::*, px, size};
use std::sync::Arc;
#[test]
#[ignore = "requires a GPU or software renderer"]
fn capture_graph() -> gpui::Result<()> {
    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(gwa_ui::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| gwa_ui::load_fonts(cx))?;
    let window = cx.open_window(size(px(1280.), px(840.)), |window, cx| {
        cx.new(|cx| gwa_graph::GraphApp::new(window, cx))
    })?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
    let before = cx.capture_screenshot(window.into())?;
    before.save(std::env::temp_dir().join("gwa-graph.png"))?;

    // Capture a selected node mid-drag, before delivering any release.
    use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, point};
    let position = window.update(&mut cx, |app, _, _| {
        let center = gwa_canvas::viewport_center(app.viewport.bounds().unwrap());
        app.viewport
            .camera
            .world_to_window(app.node_position("Canvas").unwrap(), center)
    })?;
    let end = position + point(px(83.), px(-67.));
    let scale = cx.update_window(window.into(), |_, w, cx| {
        let button = MouseButton::Left;
        let down = MouseDownEvent {
            button,
            position,
            click_count: 1,
            ..Default::default()
        };
        w.dispatch_event(PlatformInput::MouseDown(down.clone()), cx);
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button,
                position,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        w.draw(cx).clear(cx);
        w.dispatch_event(PlatformInput::MouseDown(down), cx);
        w.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: end,
                pressed_button: Some(button),
                ..Default::default()
            }),
            cx,
        );
        w.draw(cx).clear(cx);
        w.scale_factor()
    })?;
    let frame = cx.capture_screenshot(window.into())?;
    let coords = |pos: gpui::Point<gpui::Pixels>| {
        (
            (f32::from(pos.x) * scale) as u32,
            (f32::from(pos.y) * scale) as u32,
        )
    };
    assert_eq!(frame[coords(end)], before[coords(position)]);
    assert_ne!(frame[coords(end)], frame[coords(position)]);
    frame.save(std::env::temp_dir().join("gwa-graph-drag.png"))?;
    Ok(())
}
