//! Reusable 3D viewport: orbit/pan/zoom camera, ground grid, world axes, and gyroscope gizmo.

pub mod camera;
pub mod grid;
pub mod gyroscope;
pub mod input;
pub mod lens;
pub mod navigate;
pub mod scene;

use std::{cell::Cell, time::Instant};

use gpui::{
    App, Bounds, ContentMask, Context, CursorStyle, HitboxBehavior, IntoElement, Pixels, Point,
    Window, canvas, div, prelude::*, rgb, rgba,
};
use gwa_ui::dp;

use crate::math::{Ray, Vec3};

use camera::{Camera3D, PresetView};
use gyroscope::GyroHit;
use navigate::{HeldKeys, NavMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DragMode {
    Orbit,
    Pan,
    GyroAxis(PresetView),
}

/// Implemented by any GPUI view that embeds the reusable 3D viewport.
pub trait Canvas3DHost: 'static + Sized {
    fn viewport(&self) -> &Viewport3D;
    fn viewport_mut(&mut self) -> &mut Viewport3D;
    fn focus_canvas(&self, window: &mut Window, cx: &mut App);

    fn on_canvas_click(&mut self, _ray: Ray, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn canvas_background(&self) -> u32 {
        0x121926
    }

    fn hud_selection_label(&self) -> Option<String> {
        None
    }

    /// Where `ray` first meets the host's geometry. The pointer probe uses it to
    /// stand on surfaces; without it the probe rests on the ground plane.
    /// `scene::ray_hit` answers this for `SceneObject`s.
    fn hover_point(&self, _ray: Ray) -> Option<Vec3> {
        None
    }

    fn paint_canvas(
        &self,
        _camera: &Camera3D,
        _bounds: Bounds<Pixels>,
        _ground_hover: Option<Vec3>,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }
}

pub struct Viewport3D {
    pub camera: Camera3D,
    /// The pose `reset_view` returns to. Hosts set it to frame their scene.
    pub home: Camera3D,
    pub show_grid: bool,
    pub show_axes: bool,
    pub show_gyroscope: bool,
    pub wireframe: bool,
    pub show_reticle: bool,
    pub nav: NavMode,
    pub held: HeldKeys,
    pub(crate) last_tick: Option<Instant>,
    pub hover_position: Option<Point<Pixels>>,
    pub gyro_hover: Option<GyroHit>,
    pub(crate) drag_mode: Option<DragMode>,
    pub(crate) drag_start: Option<Point<Pixels>>,
    pub(crate) drag_last: Option<Point<Pixels>>,
    pub(crate) drag_moved: bool,
    last_bounds: Cell<Option<Bounds<Pixels>>>,
}

impl Default for Viewport3D {
    fn default() -> Self {
        Self {
            camera: Camera3D::default(),
            home: Camera3D::default(),
            show_grid: true,
            show_axes: true,
            show_gyroscope: true,
            wireframe: false,
            show_reticle: true,
            nav: NavMode::Orbit,
            held: HeldKeys::default(),
            last_tick: None,
            hover_position: None,
            gyro_hover: None,
            drag_mode: None,
            drag_start: None,
            drag_last: None,
            drag_moved: false,
            last_bounds: Cell::new(None),
        }
    }
}

impl Viewport3D {
    pub fn is_dragging(&self) -> bool {
        self.drag_mode.is_some()
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.last_bounds.get()
    }

    pub fn toggle_grid(&mut self) {
        self.show_grid = !self.show_grid;
    }

    pub fn toggle_axes(&mut self) {
        self.show_axes = !self.show_axes;
    }

    pub fn toggle_gyroscope(&mut self) {
        self.show_gyroscope = !self.show_gyroscope;
        if !self.show_gyroscope {
            self.gyro_hover = None;
        }
    }

    pub fn toggle_wireframe(&mut self) {
        self.wireframe = !self.wireframe;
    }

    pub fn toggle_projection(&mut self) {
        self.camera.toggle_projection();
    }

    pub fn snap_to(&mut self, view: PresetView) {
        self.camera.snap_to(view);
        self.drag_mode = None;
    }

    pub fn reset_view(&mut self) {
        let (projection, lens) = (self.camera.projection, self.camera.lens);
        self.camera = Camera3D {
            projection,
            lens,
            ..self.home
        };
        self.drag_mode = None;
        self.held.clear();
    }

    /// The ray through the center of the canvas.
    pub fn aim_ray(&self) -> Option<Ray> {
        let bounds = self.last_bounds.get()?;
        Some(self.camera.screen_ray(bounds.center(), bounds))
    }

    /// The ray under the mouse, while it rests over the canvas (not dragging, not on the gizmo).
    pub fn hover_ray(&self) -> Option<Ray> {
        if self.is_dragging() || self.gyro_hover.is_some() {
            return None;
        }
        let pos = self.hover_position?;
        let bounds = self.last_bounds.get()?;
        bounds
            .contains(&pos)
            .then(|| self.camera.screen_ray(pos, bounds))
    }

    pub fn ground_hover(&self) -> Option<Vec3> {
        self.hover_ray()?.intersect_ground()
    }
}

pub fn element<V: Canvas3DHost>(host: &V, cx: &mut Context<V>) -> impl IntoElement {
    let view = cx.weak_entity();
    let vp = host.viewport();
    let cursor = if vp.is_dragging() {
        CursorStyle::ClosedHand
    } else if matches!(vp.gyro_hover, Some(GyroHit::Axis(_))) {
        CursorStyle::PointingHand
    } else if vp.gyro_hover.is_some() {
        CursorStyle::OpenHand
    } else {
        CursorStyle::Crosshair
    };

    let probe = probe_point(host);
    let ground_text =
        probe.map(|p| format!("Pointing at x {:+.2}  y {:+.2}  z {:+.2}", p.x, p.y, p.z));
    let selection_text = host.hud_selection_label();
    let gyro_hint = match vp.gyro_hover {
        Some(GyroHit::Axis(preset)) => Some(format!("Snap to {}", preset.label())),
        Some(GyroHit::Dial) => Some("Drag to orbit".to_string()),
        None => None,
    };
    let nav_hud = nav_readout(vp);

    div()
        .id("canvas-3d")
        .debug_selector(|| "canvas-3d".into())
        .relative()
        .flex_1()
        .min_h(dp(220.))
        .min_w_0()
        .w_full()
        .rounded(dp(14.))
        .border_1()
        .border_color(rgb(0x2a374b))
        .bg(rgb(vp.camera.lens.background(host.canvas_background())))
        .overflow_hidden()
        .cursor(cursor)
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |bounds, hitbox, window, cx| {
                    let Some(entity) = view.upgrade() else { return };
                    entity.update(cx, |host, cx| {
                        // Held movement keys are integrated here, once per painted frame.
                        let vp = host.viewport_mut();
                        if !window.is_window_active() {
                            vp.held.clear();
                        }
                        if vp.tick(Instant::now()) {
                            window.request_animation_frame();
                        }
                        host.viewport().last_bounds.set(Some(bounds));
                        let vp = host.viewport();
                        let camera = vp.camera;
                        let show_grid = vp.show_grid;
                        let show_axes = vp.show_axes;
                        let show_gyro = vp.show_gyroscope;
                        let show_reticle = vp.show_reticle;
                        let gyro_hover = vp.gyro_hover;
                        let ground_hover = vp.ground_hover();
                        let pointer = vp.hover_position.filter(|_| vp.hover_ray().is_some());
                        let probe = show_reticle.then(|| probe_point(host)).flatten();

                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            if show_grid {
                                grid::draw_grid(&camera, bounds, window);
                            }
                            if show_axes {
                                grid::draw_axes(&camera, bounds, window);
                            }
                            match (probe, ground_hover) {
                                (Some(p), _) => grid::draw_probe_ground(p, &camera, bounds, window),
                                (None, Some(hit)) => {
                                    grid::draw_ground_cursor(hit, &camera, bounds, window)
                                }
                                (None, None) => {}
                            }
                            host.paint_canvas(&camera, bounds, ground_hover, window, cx);
                            if let Some(p) = probe {
                                grid::draw_probe_drop(p, &camera, bounds, window);
                            }
                            if let (true, Some(pos)) = (show_reticle, pointer) {
                                draw_reticle(pos, window);
                            }
                            if show_gyro {
                                gyroscope::draw(&camera, bounds, gyro_hover, window, cx);
                            }
                        });
                    });

                    input::register_handlers(view, bounds, hitbox, window);
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .left(dp(14.))
                .top(dp(12.))
                .flex()
                .items_center()
                .gap(dp(10.))
                .px(dp(10.))
                .py(dp(5.))
                .rounded(dp(8.))
                .border_1()
                .border_color(rgba(0x334155aa))
                .bg(rgba(0x0f172acc))
                .text_size(dp(11.5))
                .text_color(rgb(0xcbd5e1))
                .children(nav_hud.into_iter().enumerate().map(|(i, part)| {
                    div()
                        .when(i == 0, |d| {
                            d.text_color(rgb(0xf8fafc))
                                .font_weight(gpui::FontWeight::BOLD)
                        })
                        .child(part)
                })),
        )
        .when(
            ground_text.is_some() || selection_text.is_some() || gyro_hint.is_some(),
            |d| {
                d.child(
                    div()
                        .absolute()
                        .left(dp(14.))
                        .bottom(dp(12.))
                        .flex()
                        .items_center()
                        .gap(dp(8.))
                        .px(dp(10.))
                        .py(dp(5.))
                        .rounded(dp(8.))
                        .border_1()
                        .border_color(rgba(0x334155aa))
                        .bg(rgba(0x0f172acc))
                        .text_size(dp(11.5))
                        .text_color(rgb(0xcbd5e1))
                        .when_some(selection_text, |hud, label| {
                            hud.child(div().text_color(rgb(0xfef08a)).child(label))
                        })
                        .when_some(ground_text, |hud, text| hud.child(text))
                        .when_some(gyro_hint, |hud, hint| {
                            hud.child(div().text_color(rgb(0x93c5fd)).child(hint))
                        }),
                )
            },
        )
}

/// Mode, position and zoom for the corner readout.
fn nav_readout(vp: &Viewport3D) -> Vec<String> {
    let cam = &vp.camera;
    let mut parts = vec![vp.nav.label().to_string()];
    match vp.nav {
        NavMode::Orbit => {
            let t = cam.target;
            parts.push(format!("around {:+.1} {:+.1} {:+.1}", t.x, t.y, t.z));
            parts.push(format!("distance {:.1}", cam.distance));
        }
        NavMode::Fly => {
            let e = cam.eye();
            parts.push(format!("at {:+.1} {:+.1} {:+.1}", e.x, e.y, e.z));
            parts.push(format!("lens {}°", cam.fov_degrees()));
        }
    }
    if cam.lens != lens::LensFilter::Natural {
        parts.push(cam.lens.label().to_string());
    }
    parts
}

/// What the pointer rests on: the host's surface if it reports one, else the ground.
fn probe_point<V: Canvas3DHost>(host: &V) -> Option<Vec3> {
    let ray = host.viewport().hover_ray()?;
    host.hover_point(ray).or_else(|| ray.intersect_ground())
}

/// A sight ring around the mouse pointer, which stays the system crosshair.
fn draw_reticle(at: Point<Pixels>, window: &mut Window) {
    use gpui::{PathBuilder, point, px};
    let radius = 11.0f32;
    for (width, color) in [(3.0f32, 0x0000_0060u32), (1.25, 0xf8fa_fcc0)] {
        let mut ring = PathBuilder::stroke(px(width));
        for i in 0..=32 {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            let pt = point(at.x + px(radius * a.cos()), at.y + px(radius * a.sin()));
            if i == 0 {
                ring.move_to(pt);
            } else {
                ring.line_to(pt);
            }
        }
        // Ticks outside the ring, on the four compass points.
        for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            ring.move_to(point(at.x + px(dx * radius), at.y + px(dy * radius)));
            ring.line_to(point(
                at.x + px(dx * (radius + 5.0)),
                at.y + px(dy * (radius + 5.0)),
            ));
        }
        if let Ok(path) = ring.build() {
            window.paint_path(path, rgba(color));
        }
    }
}
