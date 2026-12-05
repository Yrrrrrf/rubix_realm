use gpui::{Bounds, PathBuilder, Pixels, Window, point, px, rgb};

use crate::cube::{Axis, Cube, Face, Sticker, playback::AnimatedTurn};

use super::{
    Highlights, Pose,
    affine::{Vector, dot, rotate},
};

const EYE: Vector = [0.0, 0.0, 8.0];
const BODY: f64 = 0.462;

impl Pose {
    fn orbit(self, point: Vector) -> Vector {
        rotate(rotate(point, Axis::Y, self.yaw), Axis::X, self.pitch)
    }

    fn eye(self) -> Vector {
        let eye = rotate(rotate(EYE, Axis::X, -self.pitch), Axis::Y, -self.yaw);
        self.affine.inverse_point(eye)
    }
}

pub(super) fn paint(
    cube: &Cube,
    pose: Pose,
    animation: Option<AnimatedTurn>,
    highlighted: Option<Highlights>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let width = f64::from(f32::from(bounds.size.width));
    let height = f64::from(f32::from(bounds.size.height));
    if width <= 1.0 || height <= 1.0 {
        return;
    }
    // Allow room for the cube’s full diagonal as the view and layers rotate.
    let focal = width.min(height) * 1.25;
    let frustum = [width / (2.0 * focal), height / (2.0 * focal)];
    let eye = pose.eye();
    let turning_eye = animation.map_or(eye, |turn| rotate(eye, turn.turn.axis(), -turn.angle));
    let mut axes = Axis::ALL.map(|axis| axis as usize);
    if let Some(turn) = animation {
        axes.swap(0, turn.turn.axis() as usize);
    }

    let mut cubies = cube.cubies().map(|cubie| (cubie, false));
    if let Some(highlighted) = highlighted {
        for ((_, affected), highlight) in cubies.iter_mut().zip(highlighted.affected) {
            *affected = highlight;
        }
    }
    // Grid planes bisect neighboring cubies. Draw the far side of each plane first.
    // Testing the active axis first keeps spinning and stationary layers separated.
    let local_eye = |position| {
        if animation.is_some_and(|turn| turn.turn.affects(position)) {
            turning_eye
        } else {
            eye
        }
    };
    cubies.sort_by(|(a, _), (b, _)| {
        let a_eye = local_eye(a.position);
        let b_eye = local_eye(b.position);
        for axis in axes {
            let a_distance = (a_eye[axis] - f64::from(a.position[axis])).abs();
            let b_distance = (b_eye[axis] - f64::from(b.position[axis])).abs();
            let order = b_distance
                .total_cmp(&a_distance)
                .then_with(|| a.position[axis].cmp(&b.position[axis]));
            if order.is_ne() {
                return order;
            }
        }
        std::cmp::Ordering::Equal
    });

    for (cubie, affected) in cubies {
        let center = cubie.position.map(f64::from);
        let eye = local_eye(cubie.position);
        let layer = highlighted
            .and_then(|preview| preview.turn)
            .is_some_and(|turn| turn.affects(cubie.position));
        let turn = animation.filter(|turn| turn.turn.affects(cubie.position));
        let spin = |point| turn.map_or(point, |turn| rotate(point, turn.turn.axis(), turn.angle));
        let to_camera = |point| pose.orbit(pose.affine.point(spin(point)));
        for face in Face::ALL {
            let axis = face.axis() as usize;
            let side = f64::from(face.side());
            if (eye[axis] - center[axis]) * side <= BODY {
                continue;
            }

            let normal = pose.orbit(pose.affine.normal(spin(face.normal().map(f64::from))));
            let light = 0.77 + 0.23 * dot(normal, [0.27, 0.65, 0.71]).clamp(0.0, 1.0);
            let brightness = if highlighted.is_some() && !affected && !layer {
                light * 0.50
            } else {
                light
            };
            let sticker = cubie.sticker(face);
            let plastic = if affected && sticker.is_some() {
                0xb3a3ff
            } else {
                0x29323d
            };
            let body = face_polygon(center, face, BODY, 0.014);
            paint_polygon(
                body.map(to_camera),
                shade(plastic, brightness),
                frustum,
                focal,
                bounds,
                window,
            );
            if let Some(sticker) = sticker {
                if layer {
                    let rim = face_polygon(center, face, 0.426, 0.03);
                    paint_polygon(
                        rim.map(to_camera),
                        shade(0xffd16b, brightness),
                        frustum,
                        focal,
                        bounds,
                        window,
                    );
                }
                let sticker_face = face_polygon(center, face, 0.389, 0.038);
                paint_polygon(
                    sticker_face.map(to_camera),
                    shade(sticker_color(sticker), brightness),
                    frustum,
                    focal,
                    bounds,
                    window,
                );
            }
        }
    }
}

fn face_polygon(center: Vector, face: Face, size: f64, bevel: f64) -> [Vector; 8] {
    let (a, b) = face.axis().plane();
    let inset = size - bevel;
    let mut center = center;
    center[face.axis() as usize] += f64::from(face.side()) * BODY;
    [
        (-inset, -size),
        (inset, -size),
        (size, -inset),
        (size, inset),
        (inset, size),
        (-inset, size),
        (-size, inset),
        (-size, -inset),
    ]
    .map(|(u, v)| {
        let mut point = center;
        point[a] += u;
        point[b] += v;
        point
    })
}

fn clip_polygon(mut points: Vec<Vector>, [x, y]: [f64; 2]) -> Vec<Vector> {
    // Clip in camera space before dividing by depth, including when a matrix brings the cube close.
    let planes = [
        [0., 0., -1., EYE[2] - 0.45],
        [1., 0., -x, x * EYE[2]],
        [-1., 0., -x, x * EYE[2]],
        [0., 1., -y, y * EYE[2]],
        [0., -1., -y, y * EYE[2]],
    ];
    for [a, b, c, offset] in planes {
        let distance = |point| dot([a, b, c], point) + offset;
        if points.iter().copied().all(|point| distance(point) >= 0.0) {
            continue;
        }
        let mut output = Vec::new();
        let mut previous = *points.last().unwrap();
        let mut previous_distance = distance(previous);
        for point in points {
            let current_distance = distance(point);
            if (previous_distance >= 0.0) != (current_distance >= 0.0) {
                let fraction = previous_distance / (previous_distance - current_distance);
                output.push(std::array::from_fn(|i| {
                    previous[i] + (point[i] - previous[i]) * fraction
                }));
            }
            if current_distance >= 0.0 {
                output.push(point);
            }
            previous = point;
            previous_distance = current_distance;
        }
        points = output;
    }
    points
}

fn paint_polygon(
    points: [Vector; 8],
    color: u32,
    frustum: [f64; 2],
    focal: f64,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let clipped = clip_polygon(points.to_vec(), frustum);
    if clipped.len() < 3 {
        return;
    }
    let origin = bounds.center();
    let project = |[x, y, z]: Vector| {
        let scale = focal / (EYE[2] - z).max(0.45);
        let x = px((x * scale) as f32).clamp(-bounds.size.width / 2., bounds.size.width / 2.);
        let y = px((y * scale) as f32).clamp(-bounds.size.height / 2., bounds.size.height / 2.);
        point(origin.x + x, origin.y - y)
    };
    let mut path = PathBuilder::fill();
    path.move_to(project(clipped[0]));
    for vertex in &clipped[1..] {
        path.line_to(project(*vertex));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(color));
    }
}

fn shade(color: u32, brightness: f64) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| ((f64::from((color >> shift) & 0xff) * brightness).round() as u32) << shift)
        .sum()
}

pub(crate) fn sticker_color(sticker: Sticker) -> u32 {
    match sticker {
        Sticker::Red => 0xf05a64,
        Sticker::Orange => 0xff994c,
        Sticker::White => 0xf1f4fa,
        Sticker::Yellow => 0xf8d958,
        Sticker::Green => 0x50d49b,
        Sticker::Blue => 0x5b94fa,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_polygons_against_near_plane_and_viewport() {
        let clipped = clip_polygon(
            vec![[-12., 0., 4.], [12., 0., 4.], [1., 1., 9.], [-1., 1., 9.]],
            [0.5, 0.5],
        );
        assert!(clipped.len() >= 3);
        for [x, y, z] in clipped {
            let depth = EYE[2] - z;
            assert!(depth >= 0.45 - 1e-10);
            assert!(x.abs() <= 0.5 * depth + 1e-10);
            assert!(y.abs() <= 0.5 * depth + 1e-10);
        }
        assert!(
            clip_polygon(vec![[1., 0., 9.], [0., 1., 9.], [0., 0., 9.]], [0.5, 0.5]).is_empty()
        );
    }
}
