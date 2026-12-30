//! Interactive 3D orientation gyroscope (view gizmo) in the viewport corner.

use std::f64::consts::TAU;

use gpui::{
    App, Bounds, FontWeight, PathBuilder, Pixels, Point, TextRun, Window, point, px, rgb, rgba,
};
use gwa_core::theme;

use crate::math::Vec3;

use super::{
    camera::{Camera3D, PresetView},
    grid::{AXIS_X_COLOR, AXIS_Y_COLOR, AXIS_Z_COLOR},
};

const DIAL_RADIUS: f32 = 46.0;
const DIAL_MARGIN: f32 = 16.0;
const ARM_LENGTH: f32 = 31.0;
const POS_NODE_RADIUS: f32 = 10.5;
const NEG_NODE_RADIUS: f32 = 7.5;
const HIT_PADDING: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GyroHit {
    Axis(PresetView),
    Dial,
}

#[derive(Clone, Copy)]
struct AxisSpec {
    dir: Vec3,
    view: PresetView,
    color: u32,
    positive: bool,
    short_label: &'static str,
}

const AXES: [AxisSpec; 6] = [
    AxisSpec {
        dir: Vec3::X,
        view: PresetView::Right,
        color: AXIS_X_COLOR,
        positive: true,
        short_label: "X",
    },
    AxisSpec {
        dir: Vec3::new(-1.0, 0.0, 0.0),
        view: PresetView::Left,
        color: AXIS_X_COLOR,
        positive: false,
        short_label: "-X",
    },
    AxisSpec {
        dir: Vec3::Y,
        view: PresetView::Top,
        color: AXIS_Y_COLOR,
        positive: true,
        short_label: "Y",
    },
    AxisSpec {
        dir: Vec3::new(0.0, -1.0, 0.0),
        view: PresetView::Bottom,
        color: AXIS_Y_COLOR,
        positive: false,
        short_label: "-Y",
    },
    AxisSpec {
        dir: Vec3::Z,
        view: PresetView::Front,
        color: AXIS_Z_COLOR,
        positive: true,
        short_label: "Z",
    },
    AxisSpec {
        dir: Vec3::new(0.0, 0.0, -1.0),
        view: PresetView::Back,
        color: AXIS_Z_COLOR,
        positive: false,
        short_label: "-Z",
    },
];

/// Center of the gyroscope dial inside the viewport bounds.
pub fn dial_center(bounds: Bounds<Pixels>) -> Point<Pixels> {
    point(
        bounds.right() - px(DIAL_MARGIN + DIAL_RADIUS),
        bounds.top() + px(DIAL_MARGIN + DIAL_RADIUS),
    )
}

#[derive(Clone, Copy)]
struct ProjectedAxis {
    spec: AxisSpec,
    pos: Point<Pixels>,
    depth: f64,
    radius: f32,
}

fn projected_axes(camera: &Camera3D, bounds: Bounds<Pixels>) -> [ProjectedAxis; 6] {
    let center = dial_center(bounds);
    let mut items = AXES.map(|spec| {
        let cam = camera.dir_to_camera(spec.dir);
        let pos = point(
            center.x + px((cam.x * f64::from(ARM_LENGTH)) as f32),
            center.y - px((cam.y * f64::from(ARM_LENGTH)) as f32),
        );
        ProjectedAxis {
            spec,
            pos,
            depth: cam.z,
            radius: if spec.positive {
                POS_NODE_RADIUS
            } else {
                NEG_NODE_RADIUS
            },
        }
    });
    // Sort back-to-front: larger `cam.z` is farther away along the camera forward axis.
    items.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    items
}

/// Tests whether a window point hits an axis handle or the gyroscope dial background.
pub fn hit_test(pos: Point<Pixels>, bounds: Bounds<Pixels>, camera: &Camera3D) -> Option<GyroHit> {
    let center = dial_center(bounds);
    let axes = projected_axes(camera, bounds);
    // Check front-most handles first.
    for axis in axes.iter().rev() {
        let dx = f32::from(pos.x - axis.pos.x);
        let dy = f32::from(pos.y - axis.pos.y);
        let r = axis.radius + HIT_PADDING;
        if dx * dx + dy * dy <= r * r {
            return Some(GyroHit::Axis(axis.spec.view));
        }
    }
    let dx = f32::from(pos.x - center.x);
    let dy = f32::from(pos.y - center.y);
    if dx * dx + dy * dy <= DIAL_RADIUS * DIAL_RADIUS {
        return Some(GyroHit::Dial);
    }
    None
}

/// Paints the 3D orientation gyroscope gizmo in the top-right corner of the viewport.
pub fn draw(
    camera: &Camera3D,
    bounds: Bounds<Pixels>,
    hovered: Option<GyroHit>,
    window: &mut Window,
    cx: &mut App,
) {
    if f32::from(bounds.size.width) < 140.0 || f32::from(bounds.size.height) < 140.0 {
        return;
    }

    let center = dial_center(bounds);

    // Dial backdrop + outer gimbal ring.
    let bg_alpha = if hovered.is_some() {
        0x111827cc
    } else {
        0x11182799
    };
    paint_circle_fill(center, DIAL_RADIUS, rgba(bg_alpha), window);
    paint_circle_stroke(
        center,
        DIAL_RADIUS,
        px(1.25),
        rgba(if hovered.is_some() {
            0x64748bcc
        } else {
            0x334155aa
        }),
        window,
    );

    // Subtle 3D equatorial gimbal ring (XZ plane) so pitch/roll tilt is immediately readable.
    draw_equator_ring(center, camera, window);

    // Draw axes back-to-front.
    let axes = projected_axes(camera, bounds);
    for axis in axes {
        let is_hovered = hovered == Some(GyroHit::Axis(axis.spec.view));

        // Connecting spoke for positive axes (and faint spoke when a negative axis is hovered).
        if axis.spec.positive || is_hovered {
            let mut spoke = PathBuilder::stroke(px(if axis.spec.positive { 2.0 } else { 1.25 }));
            spoke.move_to(center);
            spoke.line_to(axis.pos);
            if let Ok(path) = spoke.build() {
                let spoke_color = if axis.spec.positive {
                    with_alpha(axis.spec.color, 0xd8)
                } else {
                    with_alpha(axis.spec.color, 0x88)
                };
                window.paint_path(path, rgba(spoke_color));
            }
        }

        // Axis node sphere/circle.
        if axis.spec.positive {
            let fill = if is_hovered {
                brighten(axis.spec.color, 1.18)
            } else {
                axis.spec.color
            };
            paint_circle_fill(axis.pos, axis.radius, rgb(fill), window);
            if is_hovered {
                paint_circle_stroke(axis.pos, axis.radius + 1.5, px(1.5), rgb(0xffffff), window);
            }
        } else {
            let fill = if is_hovered {
                with_alpha(axis.spec.color, 0xd0)
            } else {
                0x1b2435dd
            };
            paint_circle_fill(axis.pos, axis.radius, rgba(fill), window);
            paint_circle_stroke(
                axis.pos,
                axis.radius,
                px(1.5),
                rgb(if is_hovered {
                    0xffffff
                } else {
                    axis.spec.color
                }),
                window,
            );
        }

        // Crisp label on positive axes (and on hovered negative axes).
        if axis.spec.positive || is_hovered {
            paint_label(
                axis.spec.short_label,
                axis.pos,
                if axis.spec.positive { 10.5 } else { 8.5 },
                rgb(0x0b101a),
                window,
                cx,
            );
        }
    }
}

fn draw_equator_ring(center: Point<Pixels>, camera: &Camera3D, window: &mut Window) {
    const STEPS: usize = 36;
    let mut ring = PathBuilder::stroke(px(1.0));
    for i in 0..=STEPS {
        let angle = (i as f64 / STEPS as f64) * TAU;
        let world = Vec3::new(angle.cos(), 0.0, angle.sin());
        let cam = camera.dir_to_camera(world);
        let p = point(
            center.x + px((cam.x * f64::from(ARM_LENGTH)) as f32),
            center.y - px((cam.y * f64::from(ARM_LENGTH)) as f32),
        );
        if i == 0 {
            ring.move_to(p);
        } else {
            ring.line_to(p);
        }
    }
    if let Ok(path) = ring.build() {
        window.paint_path(path, rgba(0x47556966));
    }
}

fn paint_circle_fill(center: Point<Pixels>, radius: f32, color: gpui::Rgba, window: &mut Window) {
    const SEGMENTS: usize = 24;
    let mut path = PathBuilder::fill();
    for i in 0..SEGMENTS {
        let a = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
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
        window.paint_path(path, color);
    }
}

fn paint_circle_stroke(
    center: Point<Pixels>,
    radius: f32,
    width: Pixels,
    color: gpui::Rgba,
    window: &mut Window,
) {
    const SEGMENTS: usize = 28;
    let mut path = PathBuilder::stroke(width);
    for i in 0..=SEGMENTS {
        let a = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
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
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn paint_label(
    text: &str,
    center: Point<Pixels>,
    size_px: f32,
    color: gpui::Rgba,
    window: &mut Window,
    cx: &mut App,
) {
    let mut font = window.text_style().font();
    font.family = theme::FONT_FAMILY.into();
    font.weight = FontWeight::BOLD;
    let run = TextRun {
        len: text.len(),
        font,
        color: color.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text.to_string().into(), px(size_px), &[run], None);
    let origin = point(center.x - line.width / 2.0, center.y - px(size_px * 0.62));
    let _ = line.paint(
        origin,
        px(size_px * 1.2),
        gpui::TextAlign::Left,
        None,
        window,
        cx,
    );
}

fn with_alpha(rgb_hex: u32, alpha: u32) -> u32 {
    (rgb_hex << 8) | (alpha & 0xff)
}

fn brighten(color: u32, factor: f64) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| {
            let c = f64::from((color >> shift) & 0xff) * factor;
            ((c.round() as u32).min(255)) << shift
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn gyroscope_hits_positive_axis_handle_and_snaps() {
        let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(900.0), px(640.0)));
        let cam = Camera3D::default();
        let axes = projected_axes(&cam, bounds);
        let top = axes
            .iter()
            .find(|a| a.spec.view == PresetView::Top)
            .expect("+Y handle exists");
        assert_eq!(
            hit_test(top.pos, bounds, &cam),
            Some(GyroHit::Axis(PresetView::Top))
        );
    }
}
