use crate::cube::Axis;

pub(super) type Vector = [f64; 3];

pub(crate) const IDENTITY_ROWS: [[f64; 4]; 3] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Affine {
    rows: [[f64; 4]; 3],
    inverse: [Vector; 3],
}

impl Default for Affine {
    fn default() -> Self {
        Self {
            rows: IDENTITY_ROWS,
            inverse: IDENTITY_ROWS.map(linear),
        }
    }
}

fn linear([x, y, z, _]: [f64; 4]) -> Vector {
    [x, y, z]
}

pub(super) fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(super) fn rotate(mut point: Vector, axis: Axis, angle: f64) -> Vector {
    let (a, b) = axis.plane();
    let (sine, cosine) = angle.sin_cos();
    (point[a], point[b]) = (
        cosine * point[a] - sine * point[b],
        sine * point[a] + cosine * point[b],
    );
    point
}

impl Affine {
    /// Row-major homogeneous matrix. The final row is always [0, 0, 0, 1].
    pub(crate) fn new(rows: [[f64; 4]; 3]) -> Result<Self, &'static str> {
        if rows
            .iter()
            .flatten()
            .any(|value| !value.is_finite() || value.abs() > f64::from(f32::MAX))
        {
            return Err("Use finite matrix values within the 32-bit rendering range.");
        }

        let matrix = rows.map(linear);
        let scale = matrix
            .iter()
            .flatten()
            .fold(0.0_f64, |max, value| max.max(value.abs()));
        if scale == 0.0 {
            return Err("The upper-left 3×3 must be invertible.");
        }
        if scale < f64::from(f32::MIN_POSITIVE) {
            return Err("The upper-left 3×3 is too small to render.");
        }
        let [a, b, c] = matrix.map(|row| row.map(|value| value / scale));
        let cofactors = [cross(b, c), cross(c, a), cross(a, b)];
        let det = dot(a, cofactors[0]);
        if det.abs() < 1e-12 {
            return Err("The upper-left 3×3 is singular or too close to singular.");
        }

        let inverse =
            std::array::from_fn(|i| std::array::from_fn(|j| cofactors[j][i] / det / scale));
        if inverse.iter().flatten().any(|value| !value.is_finite()) {
            return Err("The inverse is outside the supported numeric range.");
        }
        Ok(Self { rows, inverse })
    }

    pub(super) fn point(self, point: Vector) -> Vector {
        self.rows.map(|row| dot(linear(row), point) + row[3])
    }

    pub(super) fn inverse_point(self, point: Vector) -> Vector {
        let relative = std::array::from_fn(|index| point[index] - self.rows[index][3]);
        self.inverse.map(|row| dot(row, relative))
    }

    pub(super) fn normal(self, normal: Vector) -> Vector {
        // Normalize before the length calculation to support very small or large scales.
        let transformed = std::array::from_fn(|i| dot(self.inverse.map(|row| row[i]), normal));
        let max = transformed
            .iter()
            .fold(0.0_f64, |max, value| max.max(value.abs()));
        let scaled = transformed.map(|value| value / max);
        let length = dot(scaled, scaled).sqrt();
        scaled.map(|value| value / length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affine_transforms_and_inverts_translation_shear_and_reflection() {
        let transform =
            Affine::new([[2., 1., 0., 4.], [0., -3., 1., 1.], [0., 0., 2., -2.]]).unwrap();
        let original = [1., 2., 3.];
        let changed = transform.point(original);
        assert_eq!(changed, [8., -2., 4.]);
        let restored = transform.inverse_point(changed);
        for (actual, expected) in restored.into_iter().zip(original) {
            assert!((actual - expected).abs() < 1e-12);
        }
        let normal = transform.normal([1., 0., 0.]);
        assert!(dot(normal, [1., -3., 0.]).abs() < 1e-12);
        assert!(dot(normal, [0., 1., 2.]).abs() < 1e-12);
    }

    #[test]
    fn rejects_non_finite_and_degenerate_matrices() {
        for invalid in [f64::NAN, f64::INFINITY, f64::MAX] {
            let mut rows = IDENTITY_ROWS;
            rows[2][3] = invalid;
            assert!(Affine::new(rows).is_err());
        }
        let mut rows = IDENTITY_ROWS;
        rows[1] = rows[0];
        assert!(Affine::new(rows).is_err());
    }
}
