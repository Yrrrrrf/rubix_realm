//! Lens filters: a color transform every painter runs its colors through.
//!
//! The filter lives on the camera, like a filter screwed onto a real lens, so any
//! code that already receives a `Camera3D` can honor it with `camera.lens.tone(..)`.

/// How the scene's colors are re-mapped before they reach the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LensFilter {
    #[default]
    Natural,
    /// Near is bright, far is dark: a depth buffer you can look at.
    Depth,
    Mono,
    Blueprint,
    Thermal,
    Night,
}

impl LensFilter {
    pub const ALL: [Self; 6] = [
        Self::Natural,
        Self::Depth,
        Self::Mono,
        Self::Blueprint,
        Self::Thermal,
        Self::Night,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Natural => "Natural",
            Self::Depth => "Depth",
            Self::Mono => "Mono",
            Self::Blueprint => "Blueprint",
            Self::Thermal => "Thermal",
            Self::Night => "Night",
        }
    }

    pub fn next(self) -> Self {
        let ix = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        Self::ALL[(ix + 1) % Self::ALL.len()]
    }

    /// Re-maps a `0xRRGGBB` color that has no known depth (lines, overlays).
    pub fn tone(self, color: u32) -> u32 {
        self.tone_at(color, None)
    }

    /// Re-maps a color. `depth` is 0 at the camera and 1 at the far edge of the scene.
    pub fn tone_at(self, color: u32, depth: Option<f64>) -> u32 {
        let (r, g, b) = split(color);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        match self {
            Self::Natural => color,
            Self::Depth => {
                let near = 1.0 - depth.unwrap_or(0.75).clamp(0.0, 1.0);
                let v = 0.06 + 0.94 * near * near * near;
                join(v, v, v * 1.04)
            }
            Self::Mono => join(luma, luma, luma),
            Self::Blueprint => ramp(
                luma,
                &[
                    (0.0, 0x0b2a4a),
                    (0.45, 0x2f6fa8),
                    (0.8, 0x9cc8ec),
                    (1.0, 0xf2f8ff),
                ],
            ),
            Self::Thermal => ramp(
                luma,
                &[
                    (0.0, 0x05030f),
                    (0.25, 0x3b0f70),
                    (0.5, 0xc0303a),
                    (0.75, 0xf59e0b),
                    (1.0, 0xfffbe0),
                ],
            ),
            Self::Night => {
                let v = (luma * 1.6).min(1.0);
                join(v * 0.25, v, v * 0.3)
            }
        }
    }

    /// The canvas background under this filter.
    pub fn background(self, color: u32) -> u32 {
        match self {
            Self::Depth => 0x000000,
            other => other.tone(color),
        }
    }
}

fn split(c: u32) -> (f64, f64, f64) {
    let ch = |shift: u32| f64::from((c >> shift) & 0xff) / 255.0;
    (ch(16), ch(8), ch(0))
}

fn join(r: f64, g: f64, b: f64) -> u32 {
    let ch = |v: f64| ((v.clamp(0.0, 1.0) * 255.0).round() as u32) & 0xff;
    (ch(r) << 16) | (ch(g) << 8) | ch(b)
}

fn ramp(t: f64, stops: &[(f64, u32)]) -> u32 {
    let t = t.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let ((t0, c0), (t1, c1)) = (pair[0], pair[1]);
        if t <= t1 {
            let k = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
            let (r0, g0, b0) = split(c0);
            let (r1, g1, b1) = split(c1);
            return join(r0 + (r1 - r0) * k, g0 + (g1 - g0) * k, b0 + (b1 - b0) * k);
        }
    }
    stops.last().map_or(0, |s| s.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_is_identity_and_cycle_returns_home() {
        assert_eq!(LensFilter::Natural.tone(0x123456), 0x123456);
        let mut f = LensFilter::Natural;
        for _ in 0..LensFilter::ALL.len() {
            f = f.next();
        }
        assert_eq!(f, LensFilter::Natural);
    }

    #[test]
    fn depth_darkens_with_distance() {
        let near = LensFilter::Depth.tone_at(0xff0000, Some(0.1)) & 0xff;
        let far = LensFilter::Depth.tone_at(0xff0000, Some(0.9)) & 0xff;
        assert!(near > far);
    }

    #[test]
    fn mono_has_equal_channels() {
        let (r, g, b) = split(LensFilter::Mono.tone(0x3366cc));
        assert!((r - g).abs() < 1e-9 && (g - b).abs() < 1e-9);
    }
}
