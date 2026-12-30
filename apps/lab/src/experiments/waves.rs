//! Interactive 3D wave interference surface: click anywhere on the surface to drop a ripple.

use gpui::{Bounds, Pixels, Window};
use gwa_canvas3d::{Camera3D, Face3D, Ray, SceneObject, Vec3, viewport::scene};

const GRID_N: usize = 18;
const EXTENT: f64 = 4.6;
pub const MAX_RIPPLES: usize = 6;
/// Ripples fade out after this many seconds.
pub const RIPPLE_LIFETIME: f64 = 10.0;

#[derive(Clone, Copy, Debug)]
struct Ripple {
    x: f64,
    z: f64,
    born_at: f64,
}

pub struct WaveSurface {
    pub time: f64,
    ripples: Vec<Ripple>,
}

impl Default for WaveSurface {
    fn default() -> Self {
        Self {
            time: 0.0,
            ripples: Vec::new(),
        }
    }
}

impl WaveSurface {
    pub fn step(&mut self, dt: f64) {
        self.time += dt;
        self.ripples
            .retain(|r| self.time - r.born_at < RIPPLE_LIFETIME);
    }

    pub fn reset(&mut self) {
        self.time = 0.0;
        self.ripples.clear();
    }

    pub fn drop_ripple_at_ray(&mut self, ray: Ray) {
        let Some(hit) = ray.intersect_ground() else {
            return;
        };
        if hit.x.abs() > EXTENT * 1.15 || hit.z.abs() > EXTENT * 1.15 {
            return;
        }
        if self.ripples.len() >= MAX_RIPPLES {
            self.ripples.remove(0);
        }
        self.ripples.push(Ripple {
            x: hit.x.clamp(-EXTENT, EXTENT),
            z: hit.z.clamp(-EXTENT, EXTENT),
            born_at: self.time,
        });
    }

    /// Seconds since each live ripple was dropped, oldest first.
    pub fn ripple_ages(&self) -> Vec<f64> {
        self.ripples.iter().map(|r| self.time - r.born_at).collect()
    }

    pub fn clear_ripples(&mut self) {
        self.ripples.clear();
    }

    pub fn ripple_count(&self) -> usize {
        self.ripples.len()
    }

    pub fn height_at(&self, x: f64, z: f64) -> f64 {
        let r1 = ((x - 1.6).powi(2) + (z - 1.1).powi(2)).sqrt();
        let r2 = ((x + 1.8).powi(2) + (z + 1.3).powi(2)).sqrt();
        let mut h = 0.42 * (r1 * 1.75 - self.time * 2.8).sin() / (1.0 + 0.14 * r1)
            + 0.36 * (r2 * 1.9 - self.time * 2.4).sin() / (1.0 + 0.14 * r2);

        for ripple in &self.ripples {
            let age = self.time - ripple.born_at;
            let d = ((x - ripple.x).powi(2) + (z - ripple.z).powi(2)).sqrt();
            let front = age * 2.6;
            let envelope = (-0.55 * (d - front).powi(2)).exp() * (-0.28 * age).exp();
            h += 0.72 * ((d - front) * 4.5).cos() * envelope;
        }
        0.95 + h
    }

    pub fn paint(
        &self,
        wireframe: bool,
        camera: &Camera3D,
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) {
        scene::paint_objects(&self.objects(), None, wireframe, camera, bounds, window);
    }

    /// The surface as one shaded object.
    pub fn objects(&self) -> [SceneObject; 1] {
        let step = (2.0 * EXTENT) / GRID_N as f64;
        let mut grid = [[Vec3::ZERO; GRID_N + 1]; GRID_N + 1];
        for (ix, row) in grid.iter_mut().enumerate() {
            let x = -EXTENT + ix as f64 * step;
            for (iz, slot) in row.iter_mut().enumerate() {
                let z = -EXTENT + iz as f64 * step;
                *slot = Vec3::new(x, self.height_at(x, z), z);
            }
        }

        let mut faces = Vec::with_capacity(GRID_N * GRID_N * 2);
        for ix in 0..GRID_N {
            for iz in 0..GRID_N {
                let p00 = grid[ix][iz];
                let p10 = grid[ix + 1][iz];
                let p11 = grid[ix + 1][iz + 1];
                let p01 = grid[ix][iz + 1];
                let avg_y = (p00.y + p10.y + p11.y + p01.y) * 0.25;
                let color = height_color(avg_y);
                // Counter-clockwise when viewed from +Y.
                faces.push(Face3D {
                    vertices: vec![p00, p01, p11, p10],
                    color,
                });
                // Underside face so looking from below still shows the wave sheet.
                faces.push(Face3D {
                    vertices: vec![p10, p11, p01, p00],
                    color: darken(color, 0.72),
                });
            }
        }

        [SceneObject {
            id: "wave-surface",
            label: "Wave Surface",
            center: Vec3::new(0.0, 0.95, 0.0),
            pick_radius: EXTENT,
            faces,
        }]
    }
}

fn height_color(y: f64) -> u32 {
    // Map height roughly [0.25 .. 1.65] across deep blue -> cyan -> emerald -> gold.
    let t = ((y - 0.25) / 1.4).clamp(0.0, 1.0);
    if t < 0.35 {
        lerp_rgb(0x1d4ed8, 0x06b6d4, t / 0.35)
    } else if t < 0.72 {
        lerp_rgb(0x06b6d4, 0x34d399, (t - 0.35) / 0.37)
    } else {
        lerp_rgb(0x34d399, 0xfbbf24, (t - 0.72) / 0.28)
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

fn darken(color: u32, factor: f64) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| {
            let c = f64::from((color >> shift) & 0xff) * factor;
            ((c.round() as u32).min(255)) << shift
        })
        .sum()
}
