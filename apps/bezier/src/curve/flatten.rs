use super::{MAX_POINTS, Vertex};

const MAX_DEPTH: u8 = 12;

/// Emit the polyline vertices after the start, in the units of the supplied control points.
pub fn flatten(points: &[Vertex], tolerance: f64, mut line_to: impl FnMut(Vertex)) {
    if points.len() < 2 {
        return;
    }
    subdivide(points, tolerance * tolerance, MAX_DEPTH, &mut line_to);
}

fn subdivide(points: &[Vertex], tolerance_sq: f64, depth: u8, line_to: &mut impl FnMut(Vertex)) {
    let last = points.len() - 1;
    let start = points[0];
    let end = points[last];
    // The curve stays within its control polygon. Test distance to the finite chord so a loop
    // or a collinear curve that extends beyond its endpoints still gets subdivided.
    if depth == 0
        || points[1..last]
            .iter()
            .all(|&point| distance_sq(point, start, end) <= tolerance_sq)
    {
        line_to(end);
        return;
    }

    let mut work = [Vertex::default(); MAX_POINTS];
    work[..points.len()].copy_from_slice(points);
    let mut left = work;
    let mut right = work;
    for (level, left_point) in left[..points.len()].iter_mut().enumerate().skip(1) {
        let remaining = points.len() - level;
        for index in 0..remaining {
            work[index] = Vertex {
                x: (work[index].x + work[index + 1].x) * 0.5,
                y: (work[index].y + work[index + 1].y) * 0.5,
            };
        }
        *left_point = work[0];
        right[remaining - 1] = work[remaining - 1];
    }
    subdivide(&left[..points.len()], tolerance_sq, depth - 1, line_to);
    subdivide(&right[..points.len()], tolerance_sq, depth - 1, line_to);
}

fn distance_sq(point: Vertex, start: Vertex, end: Vertex) -> f64 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length_sq = dx * dx + dy * dy;
    let x = point.x - start.x;
    let y = point.y - start.y;
    let t = if length_sq == 0. {
        0.
    } else {
        ((x * dx + y * dy) / length_sq).clamp(0., 1.)
    };
    (x - t * dx).powi(2) + (y - t * dy).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_supported_degree_tracks_the_curve_to_subpixel_accuracy() {
        for count in super::super::MIN_POINTS..=MAX_POINTS {
            let degree = (count - 1) as i32;
            let points: Vec<_> = (0..count)
                .map(|i| Vertex {
                    x: i as f64 * 420. / degree as f64,
                    y: [50., -150., 300., -180., 70.][i % 5],
                })
                .collect();
            let mut polyline = vec![points[0]];
            flatten(&points, 0.3, |point| polyline.push(point));
            assert_eq!(polyline.last(), points.last());
            for index in 0..=100 {
                let t = index as f64 / 100.;
                let mut coefficient = 1.;
                let mut expected = [0., 0.];
                for (i, point) in points.iter().enumerate() {
                    let i = i as i32;
                    let weight = coefficient * t.powi(i) * (1. - t).powi(degree - i);
                    expected[0] += point.x * weight;
                    expected[1] += point.y * weight;
                    coefficient *= f64::from(degree - i) / f64::from(i + 1);
                }
                let expected = Vertex {
                    x: expected[0],
                    y: expected[1],
                };
                assert!(
                    polyline
                        .array_windows::<2>()
                        .any(|&[a, b]| distance_sq(expected, a, b) <= 0.31_f64.powi(2)),
                    "degree {degree} at t = {t}"
                );
            }
        }
    }

    #[test]
    fn coincident_endpoints_preserve_a_nonzero_curve() {
        let vertices = [0., 100., 100., 100., 0.].map(|x| Vertex { x, y: 0. });
        let mut polyline = Vec::new();
        flatten(&vertices, 0.3, |point| polyline.push(point));
        assert!(polyline.iter().any(|point| point.x >= 87.5));
        assert_eq!(polyline.last(), vertices.last());
    }
}
