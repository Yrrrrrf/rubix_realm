//! GPUI canvas viewport, camera state, clipping, grid, reticle, and reusable host trait.

pub mod camera;
pub mod grid;
pub mod input;

use std::cell::Cell;

use gpui::{
    App, Bounds, ContentMask, Context, CursorStyle, HitboxBehavior, IntoElement, Pixels, Point,
    Window, canvas, div, prelude::*, rgb,
};
use gwa_ui::dp;

use camera::{Camera, FIT_PADDING, WorldBounds, WorldPoint, viewport_center};

/// Implemented by any GPUI view that embeds the reusable 2D canvas viewport.
pub trait CanvasHost: 'static + Sized {
    fn viewport(&self) -> &Viewport;
    fn viewport_mut(&mut self) -> &mut Viewport;
    fn focus_canvas(&self, window: &mut Window, cx: &mut App);

    fn on_canvas_click(
        &mut self,
        _world: WorldPoint,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    fn wants_hover_preview(&self) -> bool {
        false
    }

    fn paint_canvas(
        &self,
        _camera: &Camera,
        _bounds: Bounds<Pixels>,
        _hover_world: Option<WorldPoint>,
        _window: &mut Window,
    ) {
    }
}

pub struct Viewport {
    pub camera: Camera,
    pub hover_position: Option<Point<Pixels>>,
    pub drag_anchor: Option<Point<Pixels>>,
    pub show_grid: bool,
    pub show_reticle: bool,
    last_bounds: Cell<Option<Bounds<Pixels>>>,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            hover_position: None,
            drag_anchor: None,
            show_grid: true,
            show_reticle: true,
            last_bounds: Cell::new(None),
        }
    }
}

impl Viewport {
    pub fn is_dragging(&self) -> bool {
        self.drag_anchor.is_some()
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.last_bounds.get()
    }

    pub fn toggle_grid(&mut self) {
        self.show_grid = !self.show_grid;
    }

    pub fn toggle_reticle(&mut self) {
        self.show_reticle = !self.show_reticle;
    }

    pub fn preview_world(&self, bounds: Bounds<Pixels>) -> Option<WorldPoint> {
        if self.is_dragging() {
            return None;
        }
        let pointer = self.hover_position?;
        if !bounds.contains(&pointer) {
            return None;
        }
        let center = viewport_center(bounds);
        Some(self.camera.window_to_world(pointer, center))
    }

    pub fn reset_zoom(&mut self) {
        self.camera.reset_zoom();
        self.drag_anchor = None;
    }

    pub fn reset_view(&mut self) {
        self.camera.reset();
        self.drag_anchor = None;
    }

    pub fn fit_drawing(&mut self, world_bounds: Option<WorldBounds>) {
        if let Some(bounds) = self.last_bounds.get() {
            self.camera
                .fit_bounds(world_bounds, bounds.size, FIT_PADDING);
        } else {
            self.camera.reset();
        }
        self.drag_anchor = None;
    }
}

pub fn element<V: CanvasHost>(host: &V, cx: &mut Context<V>) -> impl IntoElement {
    let view = cx.weak_entity();
    let cursor = if host.viewport().is_dragging() {
        CursorStyle::ClosedHand
    } else {
        CursorStyle::Crosshair
    };

    div()
        .id("drawing-canvas")
        .debug_selector(|| "drawing-canvas".into())
        .relative()
        .flex_1()
        .min_h(dp(200.))
        .min_w_0()
        .w_full()
        .rounded(dp(14.))
        .border_1()
        .border_color(rgb(0x2a374b))
        .bg(rgb(0x151e2d))
        .overflow_hidden()
        .cursor(cursor)
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |bounds, hitbox, window, cx| {
                    let Some(entity) = view.upgrade() else { return };
                    let host = entity.read(cx);
                    let viewport = host.viewport();
                    viewport.last_bounds.set(Some(bounds));

                    let camera = viewport.camera;
                    let active_hover = viewport
                        .hover_position
                        .filter(|_| !viewport.is_dragging())
                        .filter(|pos| hitbox.content_mask.bounds.contains(pos));
                    let hover_world = active_hover
                        .map(|pos| camera.window_to_world(pos, viewport_center(bounds)));

                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        if viewport.show_grid {
                            grid::draw(&camera, bounds, window);
                        }
                        if viewport.show_reticle
                            && let Some(pos) = active_hover
                        {
                            grid::draw_reticle(pos, bounds, window);
                        }
                        host.paint_canvas(&camera, bounds, hover_world, window);
                    });

                    input::register_handlers(view, bounds, hitbox, window);
                },
            )
            .size_full(),
        )
}
