mod controls;
pub mod math;
pub mod viewport;

use gpui::{App, Bounds, Context, FocusHandle, Pixels, Window, prelude::*, rgb};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, Zoomable, app_root, dp};

pub use controls::viewport_controls;
pub use math::{Ray, Vec3};
pub use viewport::{
    Canvas3DHost, Viewport3D,
    camera::{Camera3D, MAX_DISTANCE, MIN_DISTANCE, PresetView, Projection},
    gyroscope::GyroHit,
    lens::LensFilter,
    navigate::{
        CycleLens, HeldKeys, Move, NavMode, ResetView, ToggleGrid, ToggleNavMode, ToggleProjection,
        ToggleReticle, ToggleWireframe, ViewFront, ViewIso, ViewRight, ViewTop, bind_viewport_keys,
        viewport_input,
    },
    scene::{Face3D, SceneObject},
};

const KEY_CONTEXT: &str = "Canvas3D";

pub struct Canvas3DApp {
    focus: FocusHandle,
    zoom: Zoom,
    pub viewport: Viewport3D,
    pub objects: Vec<SceneObject>,
    pub selected: Option<usize>,
}

impl Canvas3DApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            focus,
            zoom: Zoom::default(),
            viewport: Viewport3D::default(),
            objects: viewport::scene::demo_scene(),
            selected: None,
        }
    }

    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.viewport.reset_view();
        cx.notify();
    }

    pub fn snap_to(&mut self, view: PresetView, cx: &mut Context<Self>) {
        self.viewport.snap_to(view);
        cx.notify();
    }
}

impl Canvas3DHost for Canvas3DApp {
    fn viewport(&self) -> &Viewport3D {
        &self.viewport
    }

    fn viewport_mut(&mut self) -> &mut Viewport3D {
        &mut self.viewport
    }

    fn focus_canvas(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    fn on_canvas_click(&mut self, ray: Ray, _window: &mut Window, cx: &mut Context<Self>) {
        self.selected = viewport::scene::pick_object(&self.objects, ray);
        cx.notify();
    }

    fn hover_point(&self, ray: Ray) -> Option<Vec3> {
        viewport::scene::ray_hit(&self.objects, ray).map(|(_, p)| p)
    }

    fn hud_selection_label(&self) -> Option<String> {
        let obj = self.objects.get(self.selected?)?;
        Some(format!(
            "Selected: {} ({:+.1}, {:+.1}, {:+.1})",
            obj.label, obj.center.x, obj.center.y, obj.center.z
        ))
    }

    fn paint_canvas(
        &self,
        camera: &Camera3D,
        bounds: Bounds<Pixels>,
        _ground_hover: Option<Vec3>,
        window: &mut Window,
        _cx: &mut App,
    ) {
        viewport::scene::paint_objects(
            &self.objects,
            self.selected,
            self.viewport.wireframe,
            camera,
            bounds,
            window,
        );
    }
}

impl Zoomable for Canvas3DApp {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}

impl Render for Canvas3DApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(&self.focus, cx)
            .key_context("App Canvas3D")
            .map(|root| viewport_input(root, cx))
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
    bind_viewport_keys(cx, KEY_CONTEXT);
}

pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "Canvas 3D",
            app_id: "dev.yrrrrrf.gwa.gpui.canvas3d",
            width: 1180.,
            height: 780.,
        },
        bind_keys,
        Canvas3DApp::new,
    );
}
