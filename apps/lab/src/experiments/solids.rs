//! Platonic solids gallery with tumbling animation, face explosion, and Euler stats (V - E + F = 2).

use std::f64::consts::TAU;

use gpui::{Bounds, Pixels, Window};
use gwa_canvas3d::{Camera3D, Face3D, Ray, SceneObject, Vec3, viewport::scene};

pub struct SolidMeta {
    pub name: &'static str,
    pub color: u32,
    pub vertices: usize,
    pub edges: usize,
    pub faces: usize,
}

const METAS: [SolidMeta; 4] = [
    SolidMeta {
        name: "Tetrahedron",
        color: 0xf87171,
        vertices: 4,
        edges: 6,
        faces: 4,
    },
    SolidMeta {
        name: "Cube",
        color: 0x60a5fa,
        vertices: 8,
        edges: 12,
        faces: 6,
    },
    SolidMeta {
        name: "Octahedron",
        color: 0x4ade80,
        vertices: 6,
        edges: 12,
        faces: 8,
    },
    SolidMeta {
        name: "Icosahedron",
        color: 0xc084fc,
        vertices: 12,
        edges: 30,
        faces: 20,
    },
];

pub struct PlatonicGallery {
    pub time: f64,
    pub exploded: bool,
    pub selected: Option<usize>,
}

impl Default for PlatonicGallery {
    fn default() -> Self {
        Self {
            time: 0.0,
            exploded: false,
            selected: None,
        }
    }
}

impl PlatonicGallery {
    pub fn step(&mut self, dt: f64) {
        self.time += dt;
    }

    pub fn reset(&mut self) {
        self.time = 0.0;
        self.exploded = false;
        self.selected = None;
    }

    pub fn toggle_explode(&mut self) {
        self.exploded = !self.exploded;
    }

    pub fn objects(&self) -> Vec<SceneObject> {
        let ring_r = 2.75;
        let explode = if self.exploded { 0.42 } else { 0.0 };
        let centers: Vec<Vec3> = (0..4)
            .map(|i| {
                let a = (i as f64 / 4.0) * TAU + 0.4;
                Vec3::new(
                    ring_r * a.cos(),
                    1.35 + 0.16 * (self.time * 1.4 + a).sin(),
                    ring_r * a.sin(),
                )
            })
            .collect();

        vec![
            build_solid(
                "tetra",
                "Tetrahedron",
                centers[0],
                tetra_faces(0.95, 0xf87171),
                self.time * 0.65,
                explode,
            ),
            build_solid(
                "cube",
                "Hexahedron (Cube)",
                centers[1],
                cube_faces(0.72, 0x60a5fa),
                self.time * 0.55 + 0.6,
                explode,
            ),
            build_solid(
                "octa",
                "Octahedron",
                centers[2],
                octa_faces(0.95, 0x4ade80),
                self.time * 0.72 + 1.2,
                explode,
            ),
            build_solid(
                "icosa",
                "Icosahedron",
                centers[3],
                icosa_faces(0.95, 0xc084fc),
                self.time * 0.48 + 1.8,
                explode,
            ),
        ]
    }

    pub fn pick(&mut self, ray: Ray) {
        let objs = self.objects();
        self.selected = scene::pick_object(&objs, ray);
    }

    pub fn metas() -> &'static [SolidMeta] {
        &METAS
    }

    pub fn select(&mut self, index: usize) {
        self.selected = if self.selected == Some(index) {
            None
        } else {
            Some(index)
        };
    }

    pub fn hud_label(&self) -> Option<String> {
        let meta = METAS.get(self.selected?)?;
        let chi = meta.vertices as isize - meta.edges as isize + meta.faces as isize;
        Some(format!(
            "{} · V={} E={} F={} (V-E+F={})",
            meta.name, meta.vertices, meta.edges, meta.faces, chi
        ))
    }

    pub fn paint(
        &self,
        wireframe: bool,
        camera: &Camera3D,
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) {
        let objs = self.objects();
        scene::paint_objects(&objs, self.selected, wireframe, camera, bounds, window);
    }
}

fn rotate_xy(v: Vec3, angle: f64) -> Vec3 {
    let (sy, cy) = angle.sin_cos();
    let (sx, cx) = (angle * 0.63).sin_cos();
    // Y rotation then X tilt.
    let x1 = v.x * cy + v.z * sy;
    let z1 = -v.x * sy + v.z * cy;
    let y2 = v.y * cx - z1 * sx;
    let z2 = v.y * sx + z1 * cx;
    Vec3::new(x1, y2, z2)
}

fn build_solid(
    id: &'static str,
    label: &'static str,
    center: Vec3,
    raw_faces: Vec<Face3D>,
    angle: f64,
    explode: f64,
) -> SceneObject {
    let faces = raw_faces
        .into_iter()
        .map(|f| {
            let rotated: Vec<Vec3> = f
                .vertices
                .into_iter()
                .map(|v| rotate_xy(v, angle))
                .collect();
            let offset = if explode > 0.0 && rotated.len() >= 3 {
                let n = (rotated[1] - rotated[0])
                    .cross(rotated[2] - rotated[0])
                    .normalized();
                n * explode
            } else {
                Vec3::ZERO
            };
            Face3D {
                vertices: rotated.into_iter().map(|v| center + v + offset).collect(),
                color: f.color,
            }
        })
        .collect();
    SceneObject {
        id,
        label,
        center,
        pick_radius: 1.15 + explode,
        faces,
    }
}

fn tetra_faces(scale: f64, color: u32) -> Vec<Face3D> {
    let v = [
        Vec3::new(1.0, 1.0, 1.0).normalized() * scale,
        Vec3::new(1.0, -1.0, -1.0).normalized() * scale,
        Vec3::new(-1.0, 1.0, -1.0).normalized() * scale,
        Vec3::new(-1.0, -1.0, 1.0).normalized() * scale,
    ];
    [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]
        .into_iter()
        .map(|[a, b, c]| Face3D {
            vertices: vec![v[a], v[b], v[c]],
            color,
        })
        .collect()
}

fn cube_faces(h: f64, color: u32) -> Vec<Face3D> {
    let p = |x: f64, y: f64, z: f64| Vec3::new(x * h, y * h, z * h);
    vec![
        Face3D {
            vertices: vec![
                p(-1., -1., 1.),
                p(1., -1., 1.),
                p(1., 1., 1.),
                p(-1., 1., 1.),
            ],
            color,
        },
        Face3D {
            vertices: vec![
                p(1., -1., -1.),
                p(-1., -1., -1.),
                p(-1., 1., -1.),
                p(1., 1., -1.),
            ],
            color,
        },
        Face3D {
            vertices: vec![
                p(1., -1., 1.),
                p(1., -1., -1.),
                p(1., 1., -1.),
                p(1., 1., 1.),
            ],
            color,
        },
        Face3D {
            vertices: vec![
                p(-1., -1., -1.),
                p(-1., -1., 1.),
                p(-1., 1., 1.),
                p(-1., 1., -1.),
            ],
            color,
        },
        Face3D {
            vertices: vec![
                p(-1., 1., 1.),
                p(1., 1., 1.),
                p(1., 1., -1.),
                p(-1., 1., -1.),
            ],
            color,
        },
        Face3D {
            vertices: vec![
                p(-1., -1., -1.),
                p(1., -1., -1.),
                p(1., -1., 1.),
                p(-1., -1., 1.),
            ],
            color,
        },
    ]
}

fn octa_faces(r: f64, color: u32) -> Vec<Face3D> {
    let top = Vec3::new(0.0, r, 0.0);
    let bot = Vec3::new(0.0, -r, 0.0);
    let px = Vec3::new(r, 0.0, 0.0);
    let nx = Vec3::new(-r, 0.0, 0.0);
    let pz = Vec3::new(0.0, 0.0, r);
    let nz = Vec3::new(0.0, 0.0, -r);
    [
        [pz, px, top],
        [px, nz, top],
        [nz, nx, top],
        [nx, pz, top],
        [px, pz, bot],
        [nz, px, bot],
        [nx, nz, bot],
        [pz, nx, bot],
    ]
    .into_iter()
    .map(|t| Face3D {
        vertices: t.to_vec(),
        color,
    })
    .collect()
}

fn icosa_faces(r: f64, color: u32) -> Vec<Face3D> {
    super::orrery::make_icosphere("icosa", "Icosahedron", Vec3::ZERO, r, 0.0, color).faces
}
