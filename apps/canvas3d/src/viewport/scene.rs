//! Reusable 3D painter (Lambertian shading, depth sort, wireframe) and demo primitives.

use std::f64::consts::TAU;

use gpui::{Bounds, PathBuilder, Pixels, Window, px, rgb, rgba};

use crate::math::{Ray, Vec3};

use super::camera::Camera3D;

#[derive(Clone, Debug)]
pub struct Face3D {
    pub vertices: Vec<Vec3>,
    pub color: u32,
}

#[derive(Clone, Debug)]
pub struct SceneObject {
    pub id: &'static str,
    pub label: &'static str,
    pub center: Vec3,
    pub pick_radius: f64,
    pub faces: Vec<Face3D>,
}

/// Builds a small showcase of shaded 3D primitives sitting on and around the ground grid.
pub fn demo_scene() -> Vec<SceneObject> {
    vec![
        make_cube("cube", "Cube", Vec3::new(0.0, 0.9, 0.0), 0.9, 0x5b94fa),
        make_octahedron(
            "octahedron",
            "Octahedron",
            Vec3::new(2.7, 1.05, -0.8),
            0.95,
            0x50d49b,
        ),
        make_pyramid(
            "pyramid",
            "Pyramid",
            Vec3::new(-2.6, 0.0, 1.2),
            1.55,
            1.85,
            0xff994c,
        ),
        make_torus(
            "torus",
            "Torus Ring",
            Vec3::new(-0.3, 1.15, -2.9),
            0.95,
            0.28,
            18,
            10,
            0xc084fc,
        ),
    ]
}

/// Picks the closest object whose bounding sphere is intersected by `ray`.
pub fn pick_object(objects: &[SceneObject], ray: Ray) -> Option<usize> {
    objects
        .iter()
        .enumerate()
        .filter_map(|(ix, obj)| {
            ray.intersect_sphere(obj.center, obj.pick_radius)
                .map(|t| (ix, t))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(ix, _)| ix)
}

/// The nearest point where `ray` meets any face, with the index of its object.
/// Exact, unlike `pick_object`, which tests bounding spheres.
pub fn ray_hit(objects: &[SceneObject], ray: Ray) -> Option<(usize, Vec3)> {
    let mut best: Option<(usize, f64)> = None;
    for (ix, obj) in objects.iter().enumerate() {
        if ray
            .intersect_sphere(obj.center, obj.pick_radius * 1.5 + 0.5)
            .is_none()
        {
            continue;
        }
        for face in &obj.faces {
            let v = &face.vertices;
            for i in 1..v.len().saturating_sub(1) {
                if let Some(t) = ray_triangle(ray, v[0], v[i], v[i + 1])
                    && best.is_none_or(|(_, bt)| t < bt)
                {
                    best = Some((ix, t));
                }
            }
        }
    }
    best.map(|(ix, t)| (ix, ray.at(t)))
}

/// Möller–Trumbore, two-sided.
fn ray_triangle(ray: Ray, a: Vec3, b: Vec3, c: Vec3) -> Option<f64> {
    let e1 = b - a;
    let e2 = c - a;
    let p = ray.dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = ray.origin - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let w = ray.dir.dot(q) * inv;
    if w < 0.0 || u + w > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-6).then_some(t)
}

struct PreparedFace {
    screen: Vec<gpui::Point<Pixels>>,
    depth: f64,
    color: u32,
    selected: bool,
}

/// Paints a slice of 3D objects with painter's-algorithm depth sorting and directional shading.
pub fn paint_objects(
    objects: &[SceneObject],
    selected: Option<usize>,
    wireframe: bool,
    camera: &Camera3D,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let light_dir = Vec3::new(0.45, 0.82, 0.55).normalized();
    let mut prepared = Vec::new();

    for (ix, obj) in objects.iter().enumerate() {
        let is_selected = selected == Some(ix);
        for face in &obj.faces {
            if face.vertices.len() < 3 {
                continue;
            }
            let e1 = face.vertices[1] - face.vertices[0];
            let e2 = face.vertices[2] - face.vertices[0];
            let normal = e1.cross(e2).normalized();

            // Back-face culling in solid mode (keep both sides in wireframe).
            if !wireframe {
                let to_eye = match camera.projection {
                    super::camera::Projection::Perspective => {
                        (camera.eye() - face.vertices[0]).normalized()
                    }
                    super::camera::Projection::Orthographic => -camera.forward(),
                };
                if normal.dot(to_eye) <= -0.02 {
                    continue;
                }
            }

            let cam_verts: Vec<Vec3> = face
                .vertices
                .iter()
                .map(|&v| camera.world_to_camera(v))
                .collect();
            let clipped = camera.clip_camera_polygon(&cam_verts);
            if clipped.len() < 3 {
                continue;
            }

            let mut screen = Vec::with_capacity(clipped.len());
            let mut depth_sum = 0.0;
            let mut ok = true;
            for v in &clipped {
                if let Some((pt, z)) = camera.project_camera_point(*v, bounds) {
                    screen.push(pt);
                    depth_sum += z;
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }

            let ndotl = normal.dot(light_dir).max(0.0);
            let brightness = 0.42 + 0.58 * ndotl;
            let base = if is_selected {
                tint_selected(face.color)
            } else {
                face.color
            };

            prepared.push(PreparedFace {
                depth: depth_sum / clipped.len() as f64,
                screen,
                color: shade(base, brightness),
                selected: is_selected,
            });
        }
    }

    // Painter's sort: farthest first.
    prepared.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    let lens = camera.lens;
    // Depth runs from the eye to a little past the orbit target.
    let far = camera.distance + 6.0;

    for face in prepared {
        let toned = lens.tone_at(face.color, Some((face.depth / far).clamp(0.0, 1.0)));
        if !wireframe {
            let mut fill = PathBuilder::fill();
            fill.move_to(face.screen[0]);
            for &pt in &face.screen[1..] {
                fill.line_to(pt);
            }
            fill.close();
            if let Ok(path) = fill.build() {
                window.paint_path(path, rgb(toned));
            }
        }

        let stroke_width = if wireframe {
            px(1.4)
        } else if face.selected {
            px(1.5)
        } else {
            px(0.85)
        };
        let mut edge = PathBuilder::stroke(stroke_width);
        edge.move_to(face.screen[0]);
        for &pt in &face.screen[1..] {
            edge.line_to(pt);
        }
        edge.line_to(face.screen[0]);
        if let Ok(path) = edge.build() {
            let edge_color = if face.selected {
                rgba((lens.tone(0xfef08a) << 8) | 0xee)
            } else if wireframe {
                rgba((toned << 8) | 0xee)
            } else {
                rgba(0x0f172a55)
            };
            window.paint_path(path, edge_color);
        }
    }
}

fn make_cube(
    id: &'static str,
    label: &'static str,
    center: Vec3,
    half: f64,
    color: u32,
) -> SceneObject {
    let p = |x: f64, y: f64, z: f64| center + Vec3::new(x * half, y * half, z * half);
    // Outward-facing counter-clockwise quads.
    let faces = vec![
        // +Z front
        Face3D {
            vertices: vec![
                p(-1., -1., 1.),
                p(1., -1., 1.),
                p(1., 1., 1.),
                p(-1., 1., 1.),
            ],
            color,
        },
        // -Z back
        Face3D {
            vertices: vec![
                p(1., -1., -1.),
                p(-1., -1., -1.),
                p(-1., 1., -1.),
                p(1., 1., -1.),
            ],
            color,
        },
        // +X right
        Face3D {
            vertices: vec![
                p(1., -1., 1.),
                p(1., -1., -1.),
                p(1., 1., -1.),
                p(1., 1., 1.),
            ],
            color,
        },
        // -X left
        Face3D {
            vertices: vec![
                p(-1., -1., -1.),
                p(-1., -1., 1.),
                p(-1., 1., 1.),
                p(-1., 1., -1.),
            ],
            color,
        },
        // +Y top
        Face3D {
            vertices: vec![
                p(-1., 1., 1.),
                p(1., 1., 1.),
                p(1., 1., -1.),
                p(-1., 1., -1.),
            ],
            color,
        },
        // -Y bottom
        Face3D {
            vertices: vec![
                p(-1., -1., -1.),
                p(1., -1., -1.),
                p(1., -1., 1.),
                p(-1., -1., 1.),
            ],
            color,
        },
    ];
    SceneObject {
        id,
        label,
        center,
        pick_radius: half * 1.45,
        faces,
    }
}

fn make_octahedron(
    id: &'static str,
    label: &'static str,
    center: Vec3,
    r: f64,
    color: u32,
) -> SceneObject {
    let top = center + Vec3::new(0.0, r, 0.0);
    let bot = center + Vec3::new(0.0, -r, 0.0);
    let px = center + Vec3::new(r, 0.0, 0.0);
    let nx = center + Vec3::new(-r, 0.0, 0.0);
    let pz = center + Vec3::new(0.0, 0.0, r);
    let nz = center + Vec3::new(0.0, 0.0, -r);
    let tris = [
        [pz, px, top],
        [px, nz, top],
        [nz, nx, top],
        [nx, pz, top],
        [px, pz, bot],
        [nz, px, bot],
        [nx, nz, bot],
        [pz, nx, bot],
    ];
    SceneObject {
        id,
        label,
        center,
        pick_radius: r * 1.05,
        faces: tris
            .into_iter()
            .map(|t| Face3D {
                vertices: t.to_vec(),
                color,
            })
            .collect(),
    }
}

fn make_pyramid(
    id: &'static str,
    label: &'static str,
    base_center: Vec3,
    base_size: f64,
    height: f64,
    color: u32,
) -> SceneObject {
    let h = base_size * 0.5;
    let fl = base_center + Vec3::new(-h, 0.0, h);
    let fr = base_center + Vec3::new(h, 0.0, h);
    let br = base_center + Vec3::new(h, 0.0, -h);
    let bl = base_center + Vec3::new(-h, 0.0, -h);
    let apex = base_center + Vec3::new(0.0, height, 0.0);
    let faces = vec![
        Face3D {
            vertices: vec![fl, fr, apex],
            color,
        },
        Face3D {
            vertices: vec![fr, br, apex],
            color,
        },
        Face3D {
            vertices: vec![br, bl, apex],
            color,
        },
        Face3D {
            vertices: vec![bl, fl, apex],
            color,
        },
        Face3D {
            vertices: vec![bl, br, fr, fl],
            color,
        },
    ];
    SceneObject {
        id,
        label,
        center: base_center + Vec3::new(0.0, height * 0.45, 0.0),
        pick_radius: (h * h + (height * 0.5).powi(2)).sqrt(),
        faces,
    }
}

#[allow(clippy::too_many_arguments)]
fn make_torus(
    id: &'static str,
    label: &'static str,
    center: Vec3,
    major: f64,
    minor: f64,
    u_steps: usize,
    v_steps: usize,
    color: u32,
) -> SceneObject {
    let pt = |u_i: usize, v_i: usize| {
        let u = (u_i as f64 / u_steps as f64) * TAU;
        let v = (v_i as f64 / v_steps as f64) * TAU;
        let r = major + minor * v.cos();
        // Stand the torus slightly tilted for a dynamic silhouette.
        let x = r * u.cos();
        let y = r * u.sin();
        let z = minor * v.sin();
        let tilt = 0.45_f64;
        let (st, ct) = tilt.sin_cos();
        center + Vec3::new(x, y * ct - z * st, y * st + z * ct)
    };

    let mut faces = Vec::with_capacity(u_steps * v_steps);
    for u in 0..u_steps {
        for v in 0..v_steps {
            let p00 = pt(u, v);
            let p10 = pt(u + 1, v);
            let p11 = pt(u + 1, v + 1);
            let p01 = pt(u, v + 1);
            faces.push(Face3D {
                vertices: vec![p00, p10, p11, p01],
                color,
            });
        }
    }
    SceneObject {
        id,
        label,
        center,
        pick_radius: major + minor,
        faces,
    }
}

fn shade(color: u32, brightness: f64) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| {
            let c = f64::from((color >> shift) & 0xff) * brightness;
            ((c.round() as u32).min(255)) << shift
        })
        .sum()
}

fn tint_selected(color: u32) -> u32 {
    // Mix 28% warm highlight into selected objects.
    let mix = |a: u32, b: u32| ((a * 72 + b * 28) / 100).min(255);
    let r = mix((color >> 16) & 0xff, 0xfef08a >> 16);
    let g = mix((color >> 8) & 0xff, (0xfef08a >> 8) & 0xff);
    let b = mix(color & 0xff, 0xfef08a & 0xff);
    (r << 16) | (g << 8) | b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_scene_has_valid_pickable_objects() {
        let objects = demo_scene();
        assert_eq!(objects.len(), 4);
        let ray = Ray {
            origin: Vec3::new(0.0, 0.9, 6.0),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(pick_object(&objects, ray), Some(0));
    }
}
