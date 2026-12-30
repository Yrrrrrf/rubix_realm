//! 3D Solar Orrery experiment: tilted orbital rings, planets, moons, and a ringed giant.

use std::f64::consts::TAU;

use gpui::{Bounds, PathBuilder, Pixels, Window, px, rgba};
use gwa_canvas3d::{Camera3D, Face3D, Ray, SceneObject, Vec3, viewport::scene};

pub struct PlanetSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub orbit_radius: f64,
    pub body_radius: f64,
    pub speed: f64,
    pub phase: f64,
    pub inclination: f64,
    pub color: u32,
    pub has_ring: bool,
    pub has_moon: bool,
}

const PLANETS: [PlanetSpec; 4] = [
    PlanetSpec {
        id: "mercury",
        name: "Ignis (Inner)",
        orbit_radius: 1.75,
        body_radius: 0.22,
        speed: 1.65,
        phase: 0.4,
        inclination: 0.14,
        color: 0xfb923c,
        has_ring: false,
        has_moon: false,
    },
    PlanetSpec {
        id: "terra",
        name: "Terra (Moon)",
        orbit_radius: 3.1,
        body_radius: 0.34,
        speed: 0.92,
        phase: 2.1,
        inclination: -0.08,
        color: 0x38bdf8,
        has_ring: false,
        has_moon: true,
    },
    PlanetSpec {
        id: "verdant",
        name: "Verdant",
        orbit_radius: 4.55,
        body_radius: 0.28,
        speed: 0.58,
        phase: 4.3,
        inclination: 0.19,
        color: 0x4ade80,
        has_ring: false,
        has_moon: false,
    },
    PlanetSpec {
        id: "kronos",
        name: "Kronos (Ringed)",
        orbit_radius: 6.3,
        body_radius: 0.52,
        speed: 0.34,
        phase: 1.1,
        inclination: -0.15,
        color: 0xc084fc,
        has_ring: true,
        has_moon: false,
    },
];

/// A body as the inspector lists it. `orbit` is (radius, period).
pub struct Body {
    pub name: &'static str,
    pub kind: &'static str,
    pub color: u32,
    pub orbit: Option<(f64, f64)>,
}

pub struct Orrery {
    pub time: f64,
    pub selected: Option<usize>,
}

impl Default for Orrery {
    fn default() -> Self {
        Self {
            time: 0.0,
            selected: None,
        }
    }
}

impl Orrery {
    pub fn step(&mut self, dt: f64) {
        self.time += dt;
    }

    pub fn reset(&mut self) {
        self.time = 0.0;
        self.selected = None;
    }

    pub fn objects(&self) -> Vec<SceneObject> {
        let mut objs = Vec::with_capacity(PLANETS.len() + 2);
        let sun_center = Vec3::new(0.0, 1.4, 0.0);
        objs.push(make_icosphere(
            "sun",
            "Helios (Star)",
            sun_center,
            0.78,
            self.time * 0.25,
            0xfacc15,
        ));

        for spec in &PLANETS {
            let pos = orbit_pos(sun_center, spec, self.time);
            let mut body = make_icosphere(
                spec.id,
                spec.name,
                pos,
                spec.body_radius,
                self.time * 0.9,
                spec.color,
            );
            if spec.has_ring {
                add_saturn_ring(
                    &mut body.faces,
                    pos,
                    spec.body_radius * 1.45,
                    spec.body_radius * 2.15,
                    0xe9d5ff,
                );
                body.pick_radius = spec.body_radius * 1.8;
            }
            objs.push(body);

            if spec.has_moon {
                let moon_angle = self.time * 3.1;
                let moon_pos = pos
                    + Vec3::new(
                        0.72 * moon_angle.cos(),
                        0.16 * (moon_angle * 1.5).sin(),
                        0.72 * moon_angle.sin(),
                    );
                objs.push(make_icosphere(
                    "luna",
                    "Luna (Moon)",
                    moon_pos,
                    0.12,
                    self.time * 1.4,
                    0xe2e8f0,
                ));
            }
        }
        objs
    }

    pub fn pick(&mut self, ray: Ray) {
        let objs = self.objects();
        self.selected = scene::pick_object(&objs, ray);
    }

    /// Every pickable body, in the same order as `objects()`.
    pub fn bodies(&self) -> Vec<Body> {
        let mut out = vec![Body {
            name: "Helios",
            kind: "Star",
            color: 0xfacc15,
            orbit: None,
        }];
        for spec in &PLANETS {
            out.push(Body {
                name: spec.name.split(" (").next().unwrap_or(spec.name),
                kind: if spec.has_ring {
                    "Ringed giant"
                } else {
                    "Planet"
                },
                color: spec.color,
                orbit: Some((spec.orbit_radius, TAU / spec.speed)),
            });
            if spec.has_moon {
                out.push(Body {
                    name: "Luna",
                    kind: "Moon of Terra",
                    color: 0xe2e8f0,
                    orbit: Some((0.72, TAU / 3.1)),
                });
            }
        }
        out
    }

    pub fn select(&mut self, index: usize) {
        self.selected = if self.selected == Some(index) {
            None
        } else {
            Some(index)
        };
    }

    /// Distance of the selected body from the star.
    pub fn selected_distance(&self) -> Option<f64> {
        let obj = self.objects().into_iter().nth(self.selected?)?;
        Some((obj.center - Vec3::new(0.0, 1.4, 0.0)).length())
    }

    pub fn hud_label(&self) -> Option<String> {
        let objs = self.objects();
        let obj = objs.get(self.selected?)?;
        let dist = (obj.center - Vec3::new(0.0, 1.4, 0.0)).length();
        Some(format!("{} · r={dist:.2} AU", obj.label))
    }

    pub fn paint(
        &self,
        wireframe: bool,
        camera: &Camera3D,
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) {
        let sun_center = Vec3::new(0.0, 1.4, 0.0);

        // Paint tilted orbital path rings first.
        for spec in &PLANETS {
            let mut path = PathBuilder::stroke(px(1.15));
            const STEPS: usize = 64;
            for i in 0..STEPS {
                let a0 = (i as f64 / STEPS as f64) * TAU;
                let a1 = ((i + 1) as f64 / STEPS as f64) * TAU;
                let p0 = orbit_point(sun_center, spec.orbit_radius, spec.inclination, a0);
                let p1 = orbit_point(sun_center, spec.orbit_radius, spec.inclination, a1);
                push_clipped_segment(&mut path, p0, p1, camera, bounds);
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, rgba((camera.lens.tone(spec.color) << 8) | 0x48));
            }
        }

        let objs = self.objects();
        scene::paint_objects(&objs, self.selected, wireframe, camera, bounds, window);
    }
}

fn orbit_pos(center: Vec3, spec: &PlanetSpec, time: f64) -> Vec3 {
    let angle = spec.phase + time * spec.speed;
    orbit_point(center, spec.orbit_radius, spec.inclination, angle)
}

fn orbit_point(center: Vec3, radius: f64, inclination: f64, angle: f64) -> Vec3 {
    let x = radius * angle.cos();
    let z = radius * angle.sin();
    let (si, ci) = inclination.sin_cos();
    center + Vec3::new(x, z * si, z * ci)
}

fn add_saturn_ring(faces: &mut Vec<Face3D>, center: Vec3, inner: f64, outer: f64, color: u32) {
    const SEGS: usize = 24;
    let tilt = 0.35_f64;
    let (st, ct) = tilt.sin_cos();
    let pt = |r: f64, i: usize| {
        let a = (i as f64 / SEGS as f64) * TAU;
        let x = r * a.cos();
        let z = r * a.sin();
        center + Vec3::new(x, z * st, z * ct)
    };
    for i in 0..SEGS {
        let a = pt(inner, i);
        let b = pt(outer, i);
        let c = pt(outer, i + 1);
        let d = pt(inner, i + 1);
        // Double-sided ring so it stays visible from above and below.
        faces.push(Face3D {
            vertices: vec![a, b, c, d],
            color,
        });
        faces.push(Face3D {
            vertices: vec![d, c, b, a],
            color,
        });
    }
}

/// Low-poly icosahedral sphere for crisp faceted shading.
pub fn make_icosphere(
    id: &'static str,
    label: &'static str,
    center: Vec3,
    radius: f64,
    spin: f64,
    color: u32,
) -> SceneObject {
    let phi = (1.0 + 5.0_f64.sqrt()) * 0.5;
    let raw = [
        (-1.0, phi, 0.0),
        (1.0, phi, 0.0),
        (-1.0, -phi, 0.0),
        (1.0, -phi, 0.0),
        (0.0, -1.0, phi),
        (0.0, 1.0, phi),
        (0.0, -1.0, -phi),
        (0.0, 1.0, -phi),
        (phi, 0.0, -1.0),
        (phi, 0.0, 1.0),
        (-phi, 0.0, -1.0),
        (-phi, 0.0, 1.0),
    ];
    let (ss, cs) = spin.sin_cos();
    let verts: Vec<Vec3> = raw
        .into_iter()
        .map(|(x, y, z)| {
            let v = Vec3::new(x, y, z).normalized() * radius;
            let rx = v.x * cs + v.z * ss;
            let rz = -v.x * ss + v.z * cs;
            center + Vec3::new(rx, v.y, rz)
        })
        .collect();

    const INDICES: [[usize; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    let faces = INDICES
        .into_iter()
        .map(|[a, b, c]| Face3D {
            vertices: vec![verts[a], verts[b], verts[c]],
            color,
        })
        .collect();

    SceneObject {
        id,
        label,
        center,
        pick_radius: radius * 1.15,
        faces,
    }
}

pub fn push_clipped_segment(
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
