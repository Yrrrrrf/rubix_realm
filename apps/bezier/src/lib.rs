mod controls;
pub mod curve;
mod paint;

use gpui::{App, Bounds, Context, FocusHandle, Pixels, Window, prelude::*, rgb};
use gwa_canvas::{Camera, CanvasHost, Viewport, WorldPoint, viewport};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, Zoomable, app_root, dp};

use crate::{
    controls::{DegreePicker, shortcuts},
    curve::Chain,
};

pub struct BezierApp {
    focus: FocusHandle,
    zoom: Zoom,
    pub viewport: Viewport,
    pub chain: Chain,
    degree_picker: DegreePicker,
}

impl BezierApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            focus,
            zoom: Zoom::default(),
            viewport: Viewport::default(),
            chain: Chain::default(),
            degree_picker: DegreePicker::new(window, cx),
        }
    }

    pub fn fit_drawing(&mut self, cx: &mut Context<Self>) {
        let bounds = self.chain.bounds();
        self.viewport.fit_drawing(bounds);
        self.degree_picker.close();
        cx.notify();
    }

    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.viewport.reset_view();
        self.degree_picker.close();
        cx.notify();
    }

    pub fn reset_drawing(&mut self, cx: &mut Context<Self>) {
        self.chain.clear();
        self.degree_picker.close();
        cx.notify();
    }
}

impl CanvasHost for BezierApp {
    fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    fn viewport_mut(&mut self) -> &mut Viewport {
        &mut self.viewport
    }

    fn focus_canvas(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    fn on_canvas_click(
        &mut self,
        world: WorldPoint,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.chain.add(world);
    }

    fn wants_hover_preview(&self) -> bool {
        self.chain.ready_to_preview()
    }

    fn paint_canvas(
        &self,
        camera: &Camera,
        bounds: Bounds<Pixels>,
        hover_world: Option<WorldPoint>,
        window: &mut Window,
        _cx: &mut App,
    ) {
        paint::draw(&self.chain, hover_world, camera, bounds, window);
    }
}

impl Zoomable for BezierApp {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}

impl Render for BezierApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(&self.focus, cx)
            .on_action(cx.listener(|app, _: &shortcuts::Reset, _, cx| {
                app.reset_drawing(cx);
            }))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .p(dp(20.))
            .bg(rgb(0xf1f4f8))
            .text_color(rgb(0x1a2433))
            .child(controls::header(self, window, cx))
            .child(viewport::element(self, cx))
            .child(controls::footer(self))
    }
}

pub fn bind_keys(cx: &mut App) {
    gwa_ui::bind_keys(cx);
    shortcuts::bind_keys(cx);
}

pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "Bézier curves",
            app_id: "dev.yrrrrrf.gwa.gpui.bezier",
            width: 1180.,
            height: 780.,
        },
        bind_keys,
        BezierApp::new,
    );
}
