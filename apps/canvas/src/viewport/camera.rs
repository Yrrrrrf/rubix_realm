//! Pure 2D camera math: projection, inversion, pan, cursor-anchored zoom, and fit.

use gpui::{Bounds, Pixels, Point, Size, point, px};

pub const MIN_SCALE: f64 = 0.05;
pub const MAX_SCALE: f64 = 64.0;
pub const FIT_PADDING: f64 = 48.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldPoint {
    pub x: f64,
    pub y: f64,
}

impl WorldPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldBounds {
    pub min: WorldPoint,
    pub max: WorldPoint,
}

impl WorldBounds {
    pub fn from_points(points: impl IntoIterator<Item = WorldPoint>) -> Option<Self> {
        let mut iter = points.into_iter();
        let first = iter.next()?;
        let mut bounds = Self {
            min: first,
            max: first,
        };
        for p in iter {
            bounds.min.x = bounds.min.x.min(p.x);
            bounds.min.y = bounds.min.y.min(p.y);
            bounds.max.x = bounds.max.x.max(p.x);
            bounds.max.y = bounds.max.y.max(p.y);
        }
        Some(bounds)
    }

    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> WorldPoint {
        WorldPoint::new(
            (self.min.x + self.max.x) * 0.5,
            (self.min.y + self.max.y) * 0.5,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub pan: WorldPoint,
    pub scale: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan: WorldPoint::default(),
            scale: 1.0,
        }
    }
}

pub fn viewport_center(bounds: Bounds<Pixels>) -> WorldPoint {
    WorldPoint::new(
        f64::from(f32::from(bounds.origin.x)) + f64::from(f32::from(bounds.size.width)) * 0.5,
        f64::from(f32::from(bounds.origin.y)) + f64::from(f32::from(bounds.size.height)) * 0.5,
    )
}

impl Camera {
    pub fn world_to_window(&self, world: WorldPoint, center: WorldPoint) -> Point<Pixels> {
        let x = center.x + self.pan.x + self.scale * world.x;
        let y = center.y + self.pan.y + self.scale * world.y;
        point(px(x as f32), px(y as f32))
    }

    pub fn world_to_window_f64(&self, world: WorldPoint, center: WorldPoint) -> WorldPoint {
        WorldPoint::new(
            center.x + self.pan.x + self.scale * world.x,
            center.y + self.pan.y + self.scale * world.y,
        )
    }

    pub fn window_to_world(&self, window: Point<Pixels>, center: WorldPoint) -> WorldPoint {
        let x = (f64::from(f32::from(window.x)) - center.x - self.pan.x) / self.scale;
        let y = (f64::from(f32::from(window.y)) - center.y - self.pan.y) / self.scale;
        WorldPoint::new(x, y)
    }

    pub fn pan_by(&mut self, delta: WorldPoint) {
        self.pan.x += delta.x;
        self.pan.y += delta.y;
    }

    pub fn zoom_at(&mut self, cursor: Point<Pixels>, center: WorldPoint, zoom_factor: f64) {
        if !zoom_factor.is_finite() || zoom_factor <= 0.0 {
            return;
        }
        let anchor_world = self.window_to_world(cursor, center);
        let new_scale = (self.scale * zoom_factor).clamp(MIN_SCALE, MAX_SCALE);
        self.scale = new_scale;
        self.pan.x = f64::from(f32::from(cursor.x)) - center.x - new_scale * anchor_world.x;
        self.pan.y = f64::from(f32::from(cursor.y)) - center.y - new_scale * anchor_world.y;
    }

    pub fn reset(&mut self) {
        self.pan = WorldPoint::default();
        self.scale = 1.0;
    }

    /// Reset zoom to 100% while keeping the current viewport center's world point centered.
    pub fn reset_zoom(&mut self) {
        if self.scale > 0.0 {
            self.pan.x /= self.scale;
            self.pan.y /= self.scale;
        }
        self.scale = 1.0;
    }

    pub fn fit_bounds(
        &mut self,
        world_bounds: Option<WorldBounds>,
        viewport_size: Size<Pixels>,
        padding: f64,
    ) {
        let Some(bounds) = world_bounds else {
            self.reset();
            return;
        };

        let available_w = (f64::from(f32::from(viewport_size.width)) - 2.0 * padding).max(1.0);
        let available_h = (f64::from(f32::from(viewport_size.height)) - 2.0 * padding).max(1.0);
        let width = bounds.width();
        let height = bounds.height();

        let scale = match (width > 0.0, height > 0.0) {
            (true, true) => (available_w / width).min(available_h / height),
            (true, false) => available_w / width,
            (false, true) => available_h / height,
            (false, false) => 1.0,
        }
        .clamp(MIN_SCALE, MAX_SCALE);

        let center = bounds.center();
        self.scale = scale;
        self.pan = WorldPoint::new(-scale * center.x, -scale * center.y);
    }

    pub fn zoom_percent(&self) -> f64 {
        self.scale * 100.0
    }
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    fn assert_close(a: WorldPoint, b: WorldPoint, eps: f64) {
        assert!(
            (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps,
            "expected {b:?}, got {a:?} (eps={eps})"
        );
    }

    #[test]
    fn project_and_invert_round_trip_across_scales_offsets_and_viewports() {
        let cases = [
            (
                Camera {
                    pan: WorldPoint::new(0.0, 0.0),
                    scale: 1.0,
                },
                Bounds::new(point(px(20.0), px(80.0)), size(px(1080.0), px(620.0))),
            ),
            (
                Camera {
                    pan: WorldPoint::new(-240.5, 135.25),
                    scale: 0.25,
                },
                Bounds::new(point(px(10.0), px(50.0)), size(px(500.0), px(400.0))),
            ),
            (
                Camera {
                    pan: WorldPoint::new(412.0, -310.0),
                    scale: 12.5,
                },
                Bounds::new(point(px(0.0), px(0.0)), size(px(1600.0), px(900.0))),
            ),
        ];

        let worlds = [
            WorldPoint::new(0.0, 0.0),
            WorldPoint::new(150.0, -75.0),
            WorldPoint::new(-320.5, -180.25),
            WorldPoint::new(42.125, 99.75),
        ];

        for (camera, bounds) in cases {
            let center = viewport_center(bounds);
            for world in worlds {
                let win = camera.world_to_window(world, center);
                let back = camera.window_to_world(win, center);
                let eps = (1e-3 / camera.scale).max(1e-3);
                assert_close(back, world, eps);
            }
        }
    }

    #[test]
    fn zoom_at_keeps_anchor_world_under_cursor_including_at_limits() {
        let bounds = Bounds::new(point(px(20.0), px(80.0)), size(px(1000.0), px(600.0)));
        let center = viewport_center(bounds);
        let cursor = point(px(720.0), px(230.0));
        let mut camera = Camera::default();
        let target_world = camera.window_to_world(cursor, center);

        for factor in [1.5, 2.0, 4.0, 100.0, 0.5, 0.1, 0.0001, 2.5] {
            camera.zoom_at(cursor, center, factor);
            assert!((MIN_SCALE..=MAX_SCALE).contains(&camera.scale));
            let projected = camera.world_to_window_f64(target_world, center);
            assert_close(
                projected,
                WorldPoint::new(
                    f64::from(f32::from(cursor.x)),
                    f64::from(f32::from(cursor.y)),
                ),
                1e-9,
            );
        }
    }

    #[test]
    fn resize_retains_world_point_at_viewport_center() {
        let camera = Camera {
            pan: WorldPoint::new(-120.0, 80.0),
            scale: 2.0,
        };
        let bounds_a = Bounds::new(point(px(20.0), px(60.0)), size(px(1000.0), px(600.0)));
        let bounds_b = Bounds::new(point(px(20.0), px(60.0)), size(px(640.0), px(420.0)));
        let center_a = viewport_center(bounds_a);
        let center_b = viewport_center(bounds_b);

        let world_at_a = camera.window_to_world(
            point(px(center_a.x as f32), px(center_a.y as f32)),
            center_a,
        );
        let world_at_b = camera.window_to_world(
            point(px(center_b.x as f32), px(center_b.y as f32)),
            center_b,
        );
        assert_close(world_at_a, world_at_b, 1e-9);
    }

    #[test]
    fn fit_bounds_handles_empty_single_point_axis_aligned_and_box() {
        let viewport = size(px(1000.0), px(600.0));
        let mut camera = Camera {
            pan: WorldPoint::new(300.0, -200.0),
            scale: 4.0,
        };

        camera.fit_bounds(None, viewport, FIT_PADDING);
        assert_eq!(camera, Camera::default());

        let single = WorldBounds::from_points([WorldPoint::new(400.0, -250.0)]);
        camera.fit_bounds(single, viewport, FIT_PADDING);
        assert_eq!(camera.scale, 1.0);
        assert_close(camera.pan, WorldPoint::new(-400.0, 250.0), 1e-9);

        let horiz =
            WorldBounds::from_points([WorldPoint::new(0.0, 50.0), WorldPoint::new(2000.0, 50.0)]);
        camera.fit_bounds(horiz, viewport, 50.0);
        assert!((camera.scale - 900.0 / 2000.0).abs() < 1e-9);
        assert_close(
            camera.pan,
            WorldPoint::new(-camera.scale * 1000.0, -camera.scale * 50.0),
            1e-9,
        );

        let box_bounds = WorldBounds::from_points([
            WorldPoint::new(-100.0, -200.0),
            WorldPoint::new(300.0, 600.0),
        ]);
        camera.fit_bounds(box_bounds, viewport, 50.0);
        let expected_scale = (900.0 / 400.0_f64).min(500.0 / 800.0_f64);
        assert!((camera.scale - expected_scale).abs() < 1e-9);
        assert_close(
            camera.pan,
            WorldPoint::new(-expected_scale * 100.0, -expected_scale * 200.0),
            1e-9,
        );
    }
}
