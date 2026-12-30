//! 3D Lorenz chaotic attractor with twin diverging trajectories (butterfly effect).

use std::collections::VecDeque;

use gpui::{Bounds, PathBuilder, Pixels, Window, point, px, rgb, rgba};
use gwa_canvas3d::{Camera3D, Vec3};

use super::orrery::push_clipped_segment;

pub const SIGMA: f64 = 10.0;
pub const RHO: f64 = 28.0;
pub const BETA: f64 = 8.0 / 3.0;
/// How far apart the twin trajectories start, along x.
pub const INITIAL_OFFSET: f64 = 0.0008;
const HISTORY: usize = 240;
const MAX_TRAIL: usize = 620;
const SCALE: f64 = 0.14;

pub struct LorenzChaos {
    state_a: Vec3,
    state_b: Vec3,
    trail_a: VecDeque<Vec3>,
    trail_b: VecDeque<Vec3>,
    history: VecDeque<f64>,
}

impl Default for LorenzChaos {
    fn default() -> Self {
        let mut sim = Self {
            state_a: Vec3::new(0.1, 0.0, 0.0),
            state_b: Vec3::new(0.1 + INITIAL_OFFSET, 0.0, 0.0),
            trail_a: VecDeque::with_capacity(MAX_TRAIL),
            trail_b: VecDeque::with_capacity(MAX_TRAIL),
            history: VecDeque::with_capacity(HISTORY),
        };
        // Pre-warm the butterfly wings so the attractor is immediately sculpted on frame 1.
        for _ in 0..380 {
            sim.step_rk4(0.008);
        }
        sim
    }
}

impl LorenzChaos {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn step(&mut self, dt: f64) {
        let substeps = 4;
        let h = (dt * 0.45) / f64::from(substeps);
        for _ in 0..substeps {
            self.step_rk4(h);
        }
        if self.history.len() >= HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(self.divergence());
    }

    fn step_rk4(&mut self, dt: f64) {
        self.state_a = rk4_step(self.state_a, dt);
        self.state_b = rk4_step(self.state_b, dt);
        if self.trail_a.len() >= MAX_TRAIL {
            self.trail_a.pop_front();
            self.trail_b.pop_front();
        }
        self.trail_a.push_back(to_world(self.state_a));
        self.trail_b.push_back(to_world(self.state_b));
    }

    pub fn divergence(&self) -> f64 {
        (self.state_a - self.state_b).length()
    }

    pub fn states(&self) -> (Vec3, Vec3) {
        (self.state_a, self.state_b)
    }

    /// Recent separation between the twins, one sample per frame.
    pub fn divergence_history(&self) -> &VecDeque<f64> {
        &self.history
    }

    pub fn hud_label(&self) -> String {
        format!(
            "Lorenz A({:+.1}, {:+.1}, {:+.1}) · Δ={:.2}",
            self.state_a.x,
            self.state_a.y,
            self.state_a.z,
            self.divergence()
        )
    }

    pub fn paint(&self, camera: &Camera3D, bounds: Bounds<Pixels>, window: &mut Window) {
        paint_trail(
            &self.trail_b,
            0xf97316,
            0xfef08a,
            1.35,
            camera,
            bounds,
            window,
        );
        paint_trail(
            &self.trail_a,
            0x818cf8,
            0x38bdf8,
            1.9,
            camera,
            bounds,
            window,
        );

        // Glowing leading beads.
        for (head, color) in [
            (self.trail_b.back().copied(), 0xfdba74),
            (self.trail_a.back().copied(), 0x7dd3fc),
        ] {
            if let Some(pos) = head
                && let Some((screen, _)) = camera.project(pos, bounds)
            {
                paint_bead(screen, 4.5, camera.lens.tone(color), window);
            }
        }
    }
}

fn lorenz_deriv(p: Vec3) -> Vec3 {
    Vec3::new(
        SIGMA * (p.y - p.x),
        p.x * (RHO - p.z) - p.y,
        p.x * p.y - BETA * p.z,
    )
}

fn rk4_step(p: Vec3, dt: f64) -> Vec3 {
    let k1 = lorenz_deriv(p);
    let k2 = lorenz_deriv(p + k1 * (0.5 * dt));
    let k3 = lorenz_deriv(p + k2 * (0.5 * dt));
    let k4 = lorenz_deriv(p + k3 * dt);
    p + (k1 + k2 * 2.0 + k3 * 2.0 + k4) * (dt / 6.0)
}

fn to_world(p: Vec3) -> Vec3 {
    // Map Lorenz Z (which ranges ~0..48) to vertical Y above the ground grid.
    Vec3::new(p.x * SCALE, (p.z - 2.0) * SCALE, p.y * SCALE)
}

fn paint_trail(
    trail: &VecDeque<Vec3>,
    tail_color: u32,
    head_color: u32,
    width_px: f32,
    camera: &Camera3D,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    if trail.len() < 2 {
        return;
    }
    const BUCKETS: usize = 8;
    let total = trail.len() - 1;
    let chunk = (total / BUCKETS).max(1);

    for b in 0..BUCKETS {
        let start = b * chunk;
        if start >= total {
            break;
        }
        let end = if b + 1 == BUCKETS {
            total
        } else {
            ((b + 1) * chunk).min(total)
        };
        let t = (b as f64 + 0.5) / BUCKETS as f64;
        let alpha = (48.0 + 207.0 * t).round() as u32;
        let rgb_hex = camera.lens.tone(lerp_rgb(tail_color, head_color, t));

        let mut path = PathBuilder::stroke(px(width_px));
        for i in start..end {
            push_clipped_segment(&mut path, trail[i], trail[i + 1], camera, bounds);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, rgba((rgb_hex << 8) | (alpha & 0xff)));
        }
    }
}

fn paint_bead(center: gpui::Point<Pixels>, radius: f32, color: u32, window: &mut Window) {
    const SEGS: usize = 16;
    let mut path = PathBuilder::fill();
    for i in 0..SEGS {
        let a = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
        let p = point(
            center.x + px(radius * a.cos()),
            center.y + px(radius * a.sin()),
        );
        if i == 0 {
            path.move_to(p);
        } else {
            path.line_to(p);
        }
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(color));
    }
}

fn lerp_rgb(a: u32, b: u32, t: f64) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| {
            let ca = f64::from((a >> shift) & 0xff);
            let cb = f64::from((b >> shift) & 0xff);
            (((ca + (cb - ca) * t).round() as u32).min(255)) << shift
        })
        .sum()
}
