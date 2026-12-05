mod controls;
pub mod viewport;

use gpui::{App, Context, FocusHandle, Window, prelude::*, rgb};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, Zoomable, app_root, dp};

pub use controls::viewport_controls;
pub use viewport::{
    CanvasHost, Viewport,
    camera::{Camera, FIT_PADDING, MAX_SCALE, MIN_SCALE, WorldBounds, WorldPoint, viewport_center},
};

pub struct CanvasApp {
    focus: FocusHandle,
    zoom: Zoom,
    pub viewport: Viewport,
}

impl CanvasApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            focus,
            zoom: Zoom::default(),
            viewport: Viewport::default(),
        }
    }

    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.viewport.reset_view();
        cx.notify();
    }
}

impl CanvasHost for CanvasApp {
    fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    fn viewport_mut(&mut self) -> &mut Viewport {
        &mut self.viewport
    }

    fn focus_canvas(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }
}

impl Zoomable for CanvasApp {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}

impl Render for CanvasApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(&self.focus, cx)
            .flex()
            .flex_col()
            .gap(dp(12.))
            .p(dp(20.))
            .bg(rgb(0xf1f4f8))
            .text_color(rgb(0x1a2433))
            .child(controls::header(self, cx))
            .child(viewport::element(self, cx))
            .child(controls::footer(self))
    }
}

pub fn bind_keys(cx: &mut App) {
    gwa_ui::bind_keys(cx);
}

pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "Canvas",
            app_id: "dev.yrrrrrf.gwa.gpui.canvas",
            width: 1180.,
            height: 780.,
        },
        bind_keys,
        CanvasApp::new,
    );
}
