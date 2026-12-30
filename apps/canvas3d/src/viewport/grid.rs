//! 3D ground grid (XZ plane), RGB world axes, and ground-plane cursor reticle.

use gpui::{Bounds, PathBuilder, Pixels, Point, Window, point, px, rgb, rgba};

use crate::math::Vec3;

use super::camera::Camera3D;

const GRID_EXTENT: i32 = 10;
const MAJOR_EVERY: i32 = 5;

const MINOR_COLOR: u32 = 0x1d293c;
const MAJOR_COLOR: u32 = 0x2b3e5b;
const NEG_AXIS_COLOR: u32 = 0x364a6a;
pub const AXIS_X_COLOR: u32 = 0xef5a6f;
pub const AXIS_Y_COLOR: u32 = 0x4ade80;
pub const AXIS_Z_COLOR: u32 = 0x60a5fa;

fn push_segment(
    path: &mut PathBuilder,
    a: Vec3,
    b: Vec3,
    camera: &Camera3D,
    bounds: Bounds<Pixels>,
) {
    let ca = camera.world_to_camera(a);
    let cb = camera.world_to_camera(b);
    let Some((ca, cb)) = camera.clip_camera_segment(ca, cb) else {
        return;
    };
    let (Some((pa, _)), Some((pb, _))) = (
        camera.project_camera_point(ca, bounds),
        camera.project_camera_point(cb, bounds),
    ) else {
        return;
    };
    path.move_to(pa);
    path.line_to(pb);
}

/// Paints the XZ ground grid (`y = 0`).
pub fn draw_grid(camera: &Camera3D, bounds: Bounds<Pixels>, window: &mut Window) {
    let extent = f64::from(GRID_EXTENT);
    let mut minor = PathBuilder::stroke(px(1.0));
    let mut major = PathBuilder::stroke(px(1.25));

    for i in -GRID_EXTENT..=GRID_EXTENT {
        if i == 0 {
            continue;
        }
        let v = f64::from(i);
        let target = if i.rem_euclid(MAJOR_EVERY) == 0 {
            &mut major
        } else {
            &mut minor
        };
        push_segment(
            target,
            Vec3::new(v, 0.0, -extent),
            Vec3::new(v, 0.0, extent),
            camera,
            bounds,
        );
        push_segment(
            target,
            Vec3::new(-extent, 0.0, v),
            Vec3::new(extent, 0.0, v),
            camera,
            bounds,
        );
    }

    for (path, color) in [(minor, MINOR_COLOR), (major, MAJOR_COLOR)] {
        if let Ok(path) = path.build() {
            window.paint_path(path, rgb(camera.lens.tone(color)));
        }
    }
}

/// Paints the world X/Y/Z axes at the origin.
pub fn draw_axes(camera: &Camera3D, bounds: Bounds<Pixels>, window: &mut Window) {
    let extent = f64::from(GRID_EXTENT);
    let mut neg = PathBuilder::stroke(px(1.25));
    push_segment(
        &mut neg,
        Vec3::new(-extent, 0.0, 0.0),
        Vec3::ZERO,
        camera,
        bounds,
    );
    push_segment(
        &mut neg,
        Vec3::new(0.0, 0.0, -extent),
        Vec3::ZERO,
        camera,
        bounds,
    );
    if let Ok(path) = neg.build() {
        window.paint_path(path, rgb(camera.lens.tone(NEG_AXIS_COLOR)));
    }

    for (end, color) in [
        (Vec3::new(extent, 0.0, 0.0), AXIS_X_COLOR),
        (Vec3::new(0.0, 4.0, 0.0), AXIS_Y_COLOR),
        (Vec3::new(0.0, 0.0, extent), AXIS_Z_COLOR),
    ] {
        let mut axis = PathBuilder::stroke(px(1.75));
        push_segment(&mut axis, Vec3::ZERO, end, camera, bounds);
        if let Ok(path) = axis.build() {
            window.paint_path(path, rgb(camera.lens.tone(color)));
        }
    }
}

/// Paints a small 3D crosshair on the ground plane under the mouse cursor.
pub fn draw_ground_cursor(
    hit: Vec3,
    camera: &Camera3D,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let arm = 0.28;
    let mut marker = PathBuilder::stroke(px(1.5));
    push_segment(
        &mut marker,
        Vec3::new(hit.x - arm, 0.0, hit.z),
        Vec3::new(hit.x + arm, 0.0, hit.z),
        camera,
        bounds,
    );
    push_segment(
        &mut marker,
        Vec3::new(hit.x, 0.0, hit.z - arm),
        Vec3::new(hit.x, 0.0, hit.z + arm),
        camera,
        bounds,
    );
    if let Ok(path) = marker.build() {
        window.paint_path(path, rgba((camera.lens.tone(0x7aa2f7) << 8) | 0xcc));
    }
}

const DASH: f64 = 0.14;
const PROBE_LINE: u32 = 0xe2e8f0;

/// Adds `a → b` as dashes of `DASH` world units.
fn push_dashed(
    path: &mut PathBuilder,
    a: Vec3,
    b: Vec3,
    camera: &Camera3D,
    bounds: Bounds<Pixels>,
) {
    let len = (b - a).length();
    let n = (len / DASH).ceil().max(1.0) as usize;
    for i in (0..n).step_by(2) {
        let t0 = i as f64 / n as f64;
        let t1 = ((i + 1) as f64 / n as f64).min(1.0);
        push_segment(path, a.lerp(b, t0), a.lerp(b, t1), camera, bounds);
    }
}

fn stroke(path: PathBuilder, color: u32, alpha: u32, camera: &Camera3D, window: &mut Window) {
    if let Ok(path) = path.build() {
        window.paint_path(path, rgba((camera.lens.tone(color) << 8) | alpha));
    }
}

/// The pointer's shadow on `y = 0`, painted under the scene so objects cover it.
pub fn draw_probe_ground(p: Vec3, camera: &Camera3D, bounds: Bounds<Pixels>, window: &mut Window) {
    let foot = Vec3::new(p.x, 0.0, p.z);

    // Shadow: a soft disc that shrinks as the point rises.
    let radius = (0.3 - 0.03 * p.y.abs()).clamp(0.1, 0.3);
    let ring: Option<Vec<Point<Pixels>>> = (0..24)
        .map(|i| {
            let a = i as f64 / 24.0 * std::f64::consts::TAU;
            let w = foot + Vec3::new(radius * a.cos(), 0.0, radius * a.sin());
            camera.project(w, bounds).map(|(s, _)| s)
        })
        .collect();
    if let Some(ring) = ring {
        let mut disc = PathBuilder::fill();
        disc.move_to(ring[0]);
        for &pt in &ring[1..] {
            disc.line_to(pt);
        }
        disc.close();
        if let Ok(path) = disc.build() {
            window.paint_path(path, rgba(0x0000_0070));
        }
    }
}

/// The guides, painted over the scene so they stay readable through geometry: a dashed
/// drop line from the hovered point to its shadow, guides from there back to the X and Z
/// axes (each colored by the coordinate it measures), and a dot on the point itself.
pub fn draw_probe_drop(p: Vec3, camera: &Camera3D, bounds: Bounds<Pixels>, window: &mut Window) {
    let foot = Vec3::new(p.x, 0.0, p.z);
    let mut to_x_axis = PathBuilder::stroke(px(1.25));
    push_dashed(
        &mut to_x_axis,
        foot,
        Vec3::new(p.x, 0.0, 0.0),
        camera,
        bounds,
    );
    stroke(to_x_axis, AXIS_Z_COLOR, 0xb0, camera, window);
    let mut to_z_axis = PathBuilder::stroke(px(1.25));
    push_dashed(
        &mut to_z_axis,
        foot,
        Vec3::new(0.0, 0.0, p.z),
        camera,
        bounds,
    );
    stroke(to_z_axis, AXIS_X_COLOR, 0xb0, camera, window);

    draw_ground_cursor(foot, camera, bounds, window);
    if p.y.abs() > 0.02 {
        let mut drop = PathBuilder::stroke(px(1.5));
        push_dashed(&mut drop, p, foot, camera, bounds);
        stroke(drop, AXIS_Y_COLOR, 0xe0, camera, window);
    }
    if let Some((s, _)) = camera.project(p, bounds) {
        for (r, color) in [
            (4.5f32, 0x0f172aee_u32),
            (3.0, (camera.lens.tone(PROBE_LINE) << 8) | 0xff),
        ] {
            let mut dot = PathBuilder::fill();
            for i in 0..16 {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                let pt = point(s.x + px(r * a.cos()), s.y + px(r * a.sin()));
                if i == 0 {
                    dot.move_to(pt);
                } else {
                    dot.line_to(pt);
                }
            }
            dot.close();
            if let Ok(path) = dot.build() {
                window.paint_path(path, rgba(color));
            }
        }
    }
}
