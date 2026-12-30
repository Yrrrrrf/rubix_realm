mod controls;
pub mod experiments;
mod style;

use std::time::Instant;

use gpui::{
    App, Bounds, Context, FocusHandle, KeyBinding, Pixels, Window, actions, div, prelude::*, rgb,
};
use gwa_canvas3d::{
    Camera3D, Canvas3DHost, Ray, Vec3, Viewport3D, bind_viewport_keys, viewport, viewport_input,
};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, Zoomable, app_root, dp};

pub use experiments::Experiment;
use experiments::{
    chaos::LorenzChaos, orrery::Orrery, solids::PlatonicGallery, waves::WaveSurface,
};

actions!(lab, [TogglePause, ToggleTurntable, ToggleExplode, ResetSim]);

const KEY_CONTEXT: &str = "Lab3D";
pub(crate) const SPEEDS: [f64; 3] = [0.5, 1.0, 2.0];

pub struct LabApp {
    focus: FocusHandle,
    zoom: Zoom,
    pub viewport: Viewport3D,
    pub active: Experiment,
    pub paused: bool,
    pub turntable: bool,
    speed_index: usize,
    last_frame: Instant,
    pub orrery: Orrery,
    pub waves: WaveSurface,
    pub chaos: LorenzChaos,
    pub solids: PlatonicGallery,
}

impl LabApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut viewport = Viewport3D::default();
        viewport.home.distance = 11.0;
        viewport.reset_view();
        Self {
            focus,
            zoom: Zoom::default(),
            viewport,
            active: Experiment::Orrery,
            paused: false,
            turntable: false,
            speed_index: 1,
            last_frame: Instant::now(),
            orrery: Orrery::default(),
            waves: WaveSurface::default(),
            chaos: LorenzChaos::default(),
            solids: PlatonicGallery::default(),
        }
    }

    pub fn speed(&self) -> f64 {
        SPEEDS[self.speed_index]
    }

    pub fn select_experiment(&mut self, exp: Experiment, cx: &mut Context<Self>) {
        self.active = exp;
        self.last_frame = Instant::now();
        cx.notify();
    }

    pub fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.paused = !self.paused;
        self.last_frame = Instant::now();
        cx.notify();
    }

    pub fn speed_index(&self) -> usize {
        self.speed_index
    }

    pub fn set_speed_index(&mut self, index: usize, cx: &mut Context<Self>) {
        self.speed_index = index.min(SPEEDS.len() - 1);
        cx.notify();
    }

    pub fn zoom_percent(&self) -> u32 {
        (self.zoom.factor() * 100.).round() as u32
    }

    pub fn cycle_speed(&mut self, cx: &mut Context<Self>) {
        self.speed_index = (self.speed_index + 1) % SPEEDS.len();
        cx.notify();
    }

    pub fn toggle_turntable(&mut self, cx: &mut Context<Self>) {
        self.turntable = !self.turntable;
        cx.notify();
    }

    pub fn reset_sim(&mut self, cx: &mut Context<Self>) {
        match self.active {
            Experiment::Orrery => self.orrery.reset(),
            Experiment::Waves => self.waves.reset(),
            Experiment::Chaos => self.chaos.reset(),
            Experiment::Solids => self.solids.reset(),
        }
        self.last_frame = Instant::now();
        cx.notify();
    }

    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.viewport.reset_view();
        cx.notify();
    }

    pub fn step_sim(&mut self, dt: f64) {
        let scaled = dt * self.speed();
        match self.active {
            Experiment::Orrery => self.orrery.step(scaled),
            Experiment::Waves => self.waves.step(scaled),
            Experiment::Chaos => self.chaos.step(scaled),
            Experiment::Solids => self.solids.step(scaled),
        }
        if self.turntable && !self.viewport.is_dragging() {
            self.viewport.camera.orbit(-scaled * 22.0, 0.0);
        }
    }
}

impl Canvas3DHost for LabApp {
    fn viewport(&self) -> &Viewport3D {
        &self.viewport
    }

    fn viewport_mut(&mut self) -> &mut Viewport3D {
        &mut self.viewport
    }

    fn focus_canvas(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    fn canvas_background(&self) -> u32 {
        style::INK
    }

    fn on_canvas_click(&mut self, ray: Ray, _window: &mut Window, cx: &mut Context<Self>) {
        match self.active {
            Experiment::Orrery => self.orrery.pick(ray),
            Experiment::Waves => self.waves.drop_ripple_at_ray(ray),
            Experiment::Chaos => {}
            Experiment::Solids => self.solids.pick(ray),
        }
        cx.notify();
    }

    fn hover_point(&self, ray: Ray) -> Option<Vec3> {
        let hit = |objects: &[gwa_canvas3d::SceneObject]| {
            gwa_canvas3d::viewport::scene::ray_hit(objects, ray).map(|(_, p)| p)
        };
        match self.active {
            Experiment::Orrery => hit(&self.orrery.objects()),
            Experiment::Waves => hit(&self.waves.objects()),
            Experiment::Chaos => None,
            Experiment::Solids => hit(&self.solids.objects()),
        }
    }

    fn hud_selection_label(&self) -> Option<String> {
        match self.active {
            Experiment::Orrery => self.orrery.hud_label(),
            Experiment::Waves => {
                let n = self.waves.ripple_count();
                Some(if n == 0 {
                    "Click surface to drop a ripple".to_string()
                } else {
                    format!("Active ripples: {n}")
                })
            }
            Experiment::Chaos => Some(self.chaos.hud_label()),
            Experiment::Solids => self.solids.hud_label(),
        }
    }

    fn paint_canvas(
        &self,
        camera: &Camera3D,
        bounds: Bounds<Pixels>,
        _ground_hover: Option<Vec3>,
        window: &mut Window,
        _cx: &mut App,
    ) {
        match self.active {
            Experiment::Orrery => {
                self.orrery
                    .paint(self.viewport.wireframe, camera, bounds, window)
            }
            Experiment::Waves => self
                .waves
                .paint(self.viewport.wireframe, camera, bounds, window),
            Experiment::Chaos => self.chaos.paint(camera, bounds, window),
            Experiment::Solids => {
                self.solids
                    .paint(self.viewport.wireframe, camera, bounds, window)
            }
        }
    }
}

impl Zoomable for LabApp {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}

impl Render for LabApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.paused {
            let now = Instant::now();
            let dt = now.saturating_duration_since(self.last_frame).as_secs_f64();
            self.last_frame = now;
            if dt > 0.0 {
                self.step_sim(dt.min(0.05));
            }
            window.request_animation_frame();
        }

        // Breakpoints are in logical pixels, so they follow the UI zoom.
        let width = f32::from(window.viewport_size().width) / self.zoom.factor();
        let show_inspector = width >= style::HIDE_INSPECTOR_BELOW;
        let compact_rail = width < style::COMPACT_RAIL_BELOW;

        app_root(&self.focus, cx)
            .key_context("App Lab3D")
            .on_action(cx.listener(|app, _: &TogglePause, _, cx| app.toggle_pause(cx)))
            .on_action(cx.listener(|app, _: &ToggleTurntable, _, cx| app.toggle_turntable(cx)))
            .on_action(cx.listener(|app, _: &ToggleExplode, _, cx| {
                app.solids.toggle_explode();
                cx.notify();
            }))
            .on_action(cx.listener(|app, _: &ResetSim, _, cx| app.reset_sim(cx)))
            .map(|root| viewport_input(root, cx))
            .flex()
            .bg(rgb(style::INK))
            .text_color(rgb(style::PAPER))
            .child(controls::rail(self, compact_rail, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(dp(14.))
                    .p(dp(18.))
                    .child(controls::stage_header(self, cx))
                    .child(viewport::element(self, cx)),
            )
            .when(show_inspector, |root| {
                root.child(controls::inspector(self, cx))
            })
    }
}

pub fn bind_keys(cx: &mut App) {
    gwa_ui::bind_keys(cx);
    let ctx = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("space", TogglePause, ctx),
        KeyBinding::new("t", ToggleTurntable, ctx),
        KeyBinding::new("x", ToggleExplode, ctx),
        KeyBinding::new("backspace", ResetSim, ctx),
    ]);
    bind_viewport_keys(cx, KEY_CONTEXT);
}

pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "3D Lab",
            app_id: "dev.yrrrrrf.gwa.gpui.lab",
            width: 1240.,
            height: 820.,
        },
        bind_keys,
        LabApp::new,
    );
}
