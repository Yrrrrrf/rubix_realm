//! 3D orbit/pan/zoom camera with perspective and orthographic projection.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use gpui::{Bounds, Pixels, Point, point, px};

use crate::math::{Ray, Vec3};

use super::lens::LensFilter;

pub const MIN_DISTANCE: f64 = 1.8;
pub const MAX_DISTANCE: f64 = 45.0;
pub const DEFAULT_DISTANCE: f64 = 8.5;
pub const DEFAULT_YAW: f64 = -0.68;
pub const DEFAULT_PITCH: f64 = 0.46;
pub const MAX_PITCH: f64 = FRAC_PI_2 - 0.02;
pub const NEAR_PLANE: f64 = 0.15;
pub const DEFAULT_FOV: f64 = FRAC_PI_4;
pub const MIN_FOV: f64 = 0.17; // ~10°
pub const MAX_FOV: f64 = 1.75; // ~100°

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Projection {
    #[default]
    Perspective,
    Orthographic,
}

impl Projection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Perspective => "Persp",
            Self::Orthographic => "Ortho",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Perspective => Self::Orthographic,
            Self::Orthographic => Self::Perspective,
        }
    }
}

/// Standard camera orientations reachable from the gyroscope or keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetView {
    Front,
    Back,
    Right,
    Left,
    Top,
    Bottom,
    Isometric,
}

impl PresetView {
    pub fn angles(self) -> (f64, f64) {
        match self {
            Self::Front => (0.0, 0.0),
            Self::Back => (PI, 0.0),
            Self::Right => (FRAC_PI_2, 0.0),
            Self::Left => (-FRAC_PI_2, 0.0),
            Self::Top => (0.0, MAX_PITCH),
            Self::Bottom => (0.0, -MAX_PITCH),
            Self::Isometric => (DEFAULT_YAW, DEFAULT_PITCH),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "+Z",
            Self::Back => "-Z",
            Self::Right => "+X",
            Self::Left => "-X",
            Self::Top => "+Y",
            Self::Bottom => "-Y",
            Self::Isometric => "Iso",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera3D {
    pub target: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
    pub fov_y: f64,
    pub projection: Projection,
    pub lens: LensFilter,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: DEFAULT_YAW,
            pitch: DEFAULT_PITCH,
            distance: DEFAULT_DISTANCE,
            fov_y: DEFAULT_FOV,
            projection: Projection::Perspective,
            lens: LensFilter::Natural,
        }
    }
}

impl Camera3D {
    /// Unit vector pointing from `target` toward the camera eye.
    pub fn offset_dir(&self) -> Vec3 {
        let cp = self.pitch.cos();
        Vec3::new(cp * self.yaw.sin(), self.pitch.sin(), cp * self.yaw.cos())
    }

    /// World-space eye position.
    pub fn eye(&self) -> Vec3 {
        self.target + self.offset_dir() * self.distance
    }

    /// Unit vector pointing from the eye toward `target`.
    pub fn forward(&self) -> Vec3 {
        -self.offset_dir()
    }

    /// Camera right axis in world space.
    pub fn right(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin())
    }

    /// Camera up axis in world space.
    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward()).normalized()
    }

    /// Transforms a world point into camera space (+X right, +Y up, +Z forward depth).
    pub fn world_to_camera(&self, p: Vec3) -> Vec3 {
        let rel = p - self.eye();
        Vec3::new(
            rel.dot(self.right()),
            rel.dot(self.up()),
            rel.dot(self.forward()),
        )
    }

    /// Rotates a direction vector into camera space (+X right, +Y up, +Z forward).
    pub fn dir_to_camera(&self, d: Vec3) -> Vec3 {
        Vec3::new(d.dot(self.right()), d.dot(self.up()), d.dot(self.forward()))
    }

    /// Focal length in pixels for the viewport height.
    pub fn focal_length(&self, bounds: Bounds<Pixels>) -> f64 {
        let h = f64::from(f32::from(bounds.size.height)).max(1.0);
        (0.5 * h) / (0.5 * self.fov_y).tan()
    }

    /// Projects a camera-space point (+Z forward) onto window coordinates.
    pub fn project_camera_point(
        &self,
        cam: Vec3,
        bounds: Bounds<Pixels>,
    ) -> Option<(Point<Pixels>, f64)> {
        let focal = self.focal_length(bounds);
        let scale = match self.projection {
            Projection::Perspective => {
                if cam.z <= NEAR_PLANE {
                    return None;
                }
                focal / cam.z
            }
            Projection::Orthographic => focal / self.distance.max(MIN_DISTANCE),
        };
        let center = bounds.center();
        let sx = f32::from(center.x) + (cam.x * scale) as f32;
        let sy = f32::from(center.y) - (cam.y * scale) as f32;
        Some((point(px(sx), px(sy)), cam.z))
    }

    /// Projects a world-space point onto window coordinates.
    pub fn project(&self, world: Vec3, bounds: Bounds<Pixels>) -> Option<(Point<Pixels>, f64)> {
        self.project_camera_point(self.world_to_camera(world), bounds)
    }

    /// Clips a camera-space segment against the near plane in perspective mode.
    pub fn clip_camera_segment(&self, mut a: Vec3, mut b: Vec3) -> Option<(Vec3, Vec3)> {
        if self.projection == Projection::Orthographic {
            return Some((a, b));
        }
        let a_in = a.z >= NEAR_PLANE;
        let b_in = b.z >= NEAR_PLANE;
        match (a_in, b_in) {
            (false, false) => None,
            (true, true) => Some((a, b)),
            (true, false) => {
                let t = (NEAR_PLANE - a.z) / (b.z - a.z);
                b = a.lerp(b, t);
                Some((a, b))
            }
            (false, true) => {
                let t = (NEAR_PLANE - a.z) / (b.z - a.z);
                a = a.lerp(b, t);
                Some((a, b))
            }
        }
    }

    /// Clips a camera-space polygon against the near plane in perspective mode.
    pub fn clip_camera_polygon(&self, points: &[Vec3]) -> Vec<Vec3> {
        if self.projection == Projection::Orthographic {
            return points.to_vec();
        }
        if points.len() < 3 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(points.len() + 1);
        let mut prev = *points.last().unwrap();
        let mut prev_d = prev.z - NEAR_PLANE;
        for &curr in points {
            let curr_d = curr.z - NEAR_PLANE;
            if (prev_d >= 0.0) != (curr_d >= 0.0) {
                let t = prev_d / (prev_d - curr_d);
                out.push(prev.lerp(curr, t));
            }
            if curr_d >= 0.0 {
                out.push(curr);
            }
            prev = curr;
            prev_d = curr_d;
        }
        out
    }

    /// Builds a world-space ray passing through a window point.
    pub fn screen_ray(&self, pos: Point<Pixels>, bounds: Bounds<Pixels>) -> Ray {
        let center = bounds.center();
        let dx = f64::from(f32::from(pos.x - center.x));
        let dy = f64::from(f32::from(center.y - pos.y));
        let focal = self.focal_length(bounds);
        let right = self.right();
        let up = self.up();
        let forward = self.forward();

        match self.projection {
            Projection::Perspective => {
                let dir = (right * (dx / focal) + up * (dy / focal) + forward).normalized();
                Ray {
                    origin: self.eye(),
                    dir,
                }
            }
            Projection::Orthographic => {
                let units_per_px = self.distance / focal;
                let origin = self.eye() + right * (dx * units_per_px) + up * (dy * units_per_px);
                Ray {
                    origin,
                    dir: forward,
                }
            }
        }
    }

    /// Turns the camera around `target` by pixel deltas (drag to orbit).
    pub fn orbit(&mut self, dx_px: f64, dy_px: f64) {
        self.rotate(-dx_px * DRAG_RADIANS_PER_PX, dy_px * DRAG_RADIANS_PER_PX);
    }

    /// Turns the view direction around the eye by pixel deltas (drag to look).
    pub fn look(&mut self, dx_px: f64, dy_px: f64) {
        self.turn_head(-dx_px * DRAG_RADIANS_PER_PX, dy_px * DRAG_RADIANS_PER_PX);
    }

    /// Changes yaw and pitch, keeping `target` fixed.
    pub fn rotate(&mut self, d_yaw: f64, d_pitch: f64) {
        self.yaw = wrap_angle(self.yaw + d_yaw);
        self.pitch = (self.pitch + d_pitch).clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Changes yaw and pitch, keeping the eye fixed.
    pub fn turn_head(&mut self, d_yaw: f64, d_pitch: f64) {
        let eye = self.eye();
        self.rotate(d_yaw, d_pitch);
        self.target = eye - self.offset_dir() * self.distance;
    }

    /// Moves eye and target together.
    pub fn translate(&mut self, delta: Vec3) {
        self.target = self.target + delta;
    }

    /// Forward along the ground, ignoring pitch.
    pub fn forward_flat(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }

    /// Lens zoom: narrows the field of view instead of moving the camera.
    pub fn zoom_fov(&mut self, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.fov_y = (self.fov_y / factor).clamp(MIN_FOV, MAX_FOV);
        }
    }

    /// Dolly zoom that keeps `anchor` (e.g. the point under the cursor) still on screen.
    pub fn zoom_toward(&mut self, factor: f64, anchor: Option<Vec3>) {
        let before = self.distance;
        self.zoom(factor);
        if let Some(anchor) = anchor {
            let k = self.distance / before;
            self.target = anchor + (self.target - anchor) * k;
        }
    }

    pub fn fov_degrees(&self) -> i32 {
        self.fov_y.to_degrees().round() as i32
    }

    pub fn pan(&mut self, dx_px: f64, dy_px: f64, bounds: Bounds<Pixels>) {
        let focal = self.focal_length(bounds);
        let units_per_px = self.distance / focal;
        let shift = self.right() * (-dx_px * units_per_px) + self.up() * (dy_px * units_per_px);
        self.target = self.target + shift;
    }

    pub fn zoom(&mut self, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.distance = (self.distance / factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
        }
    }

    pub fn snap_to(&mut self, view: PresetView) {
        let (yaw, pitch) = view.angles();
        self.yaw = yaw;
        self.pitch = pitch;
    }

    pub fn toggle_projection(&mut self) {
        self.projection = self.projection.toggled();
    }

    /// Back to the default pose. Projection and lens are viewing choices, so they stay.
    pub fn reset(&mut self) {
        let (projection, lens) = (self.projection, self.lens);
        *self = Self {
            projection,
            lens,
            ..Self::default()
        };
    }

    pub fn yaw_degrees(&self) -> i32 {
        self.yaw.to_degrees().round() as i32
    }

    pub fn pitch_degrees(&self) -> i32 {
        self.pitch.to_degrees().round() as i32
    }
}

const DRAG_RADIANS_PER_PX: f64 = 0.0085;

fn wrap_angle(mut angle: f64) -> f64 {
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle < -PI {
        angle += 2.0 * PI;
    }
    angle
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    fn test_bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(0.0)), size(px(800.0), px(600.0)))
    }

    #[test]
    fn camera_basis_is_orthonormal() {
        for (yaw, pitch) in [(0.0, 0.0), (0.7, 0.5), (-2.1, -0.9), (PI, MAX_PITCH)] {
            let cam = Camera3D {
                yaw,
                pitch,
                ..Default::default()
            };
            let r = cam.right();
            let u = cam.up();
            let f = cam.forward();
            assert!((r.length() - 1.0).abs() < 1e-9);
            assert!((u.length() - 1.0).abs() < 1e-9);
            assert!((f.length() - 1.0).abs() < 1e-9);
            assert!(r.dot(u).abs() < 1e-9);
            assert!(r.dot(f).abs() < 1e-9);
            assert!(u.dot(f).abs() < 1e-9);
        }
    }

    #[test]
    fn screen_ray_matches_projected_point_in_both_projections() {
        let bounds = test_bounds();
        let world = Vec3::new(1.2, 0.0, -0.8);
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let cam = Camera3D {
                projection,
                ..Default::default()
            };
            let (screen, _) = cam.project(world, bounds).expect("point is visible");
            let hit = cam
                .screen_ray(screen, bounds)
                .intersect_ground()
                .expect("ray hits ground");
            assert!((hit.x - world.x).abs() < 1e-4, "{projection:?}: {hit:?}");
            assert!((hit.z - world.z).abs() < 1e-4, "{projection:?}: {hit:?}");
        }
    }

    #[test]
    fn orbit_clamps_pitch_and_wraps_yaw() {
        let mut cam = Camera3D::default();
        cam.orbit(10_000.0, 10_000.0);
        assert!(cam.yaw >= -PI && cam.yaw <= PI);
        assert!((cam.pitch - MAX_PITCH).abs() < 1e-9);
    }

    #[test]
    fn near_plane_clipping_keeps_only_visible_geometry() {
        let cam = Camera3D::default();
        assert!(
            cam.clip_camera_segment(Vec3::new(0.0, 0.0, -2.0), Vec3::new(0.0, 0.0, -0.5))
                .is_none()
        );
        let (a, b) = cam
            .clip_camera_segment(Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 2.0, 1.0))
            .expect("segment crosses near plane");
        assert!((a.z - NEAR_PLANE).abs() < 1e-9);
        assert!((b.z - 1.0).abs() < 1e-9);
    }
}
