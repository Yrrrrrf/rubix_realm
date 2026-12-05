//! Visible world grid and origin marker painted under the viewport clip.

use gpui::{Bounds, PathBuilder, Pixels, Point, Window, point, px, rgb, rgba};

use super::camera::{Camera, WorldPoint, viewport_center};

const BASE_WORLD_STEP: f64 = 50.0;
const MIN_SCREEN_STEP: f64 = 22.0;
const MAX_SCREEN_STEP: f64 = 96.0;
const MAJOR_EVERY: i64 = 5;

const MINOR_COLOR: u32 = 0x1d293c;
const MAJOR_COLOR: u32 = 0x283852;
const AXIS_COLOR: u32 = 0x3a5275;
const ORIGIN_COLOR: u32 = 0x7aa2f7;

/// Choose a world-space grid spacing that keeps screen lines readable at any zoom.
pub fn grid_spacing(scale: f64) -> f64 {
    let mut step = BASE_WORLD_STEP;
    while step * scale < MIN_SCREEN_STEP {
        step *= 2.0;
    }
    while step * scale > MAX_SCREEN_STEP {
        step *= 0.5;
    }
    step
}

pub fn draw(camera: &Camera, bounds: Bounds<Pixels>, window: &mut Window) {
    let center = viewport_center(bounds);
    let top_left = camera.window_to_world(bounds.origin, center);
    let bottom_right = camera.window_to_world(bounds.bottom_right(), center);

    let step = grid_spacing(camera.scale);
    let min_ix = (top_left.x / step).floor() as i64;
    let max_ix = (bottom_right.x / step).ceil() as i64;
    let min_iy = (top_left.y / step).floor() as i64;
    let max_iy = (bottom_right.y / step).ceil() as i64;

    let mut minor = PathBuilder::stroke(px(1.0));
    let mut major = PathBuilder::stroke(px(1.0));
    let mut axes = PathBuilder::stroke(px(1.5));

    let top = bounds.top();
    let bottom = bounds.bottom();
    let left = bounds.left();
    let right = bounds.right();

    for ix in min_ix..=max_ix {
        let world_x = ix as f64 * step;
        let x = camera
            .world_to_window(WorldPoint::new(world_x, 0.0), center)
            .x;
        let target = if ix == 0 {
            &mut axes
        } else if ix.rem_euclid(MAJOR_EVERY) == 0 {
            &mut major
        } else {
            &mut minor
        };
        target.move_to(point(x, top));
        target.line_to(point(x, bottom));
    }

    for iy in min_iy..=max_iy {
        let world_y = iy as f64 * step;
        let y = camera
            .world_to_window(WorldPoint::new(0.0, world_y), center)
            .y;
        let target = if iy == 0 {
            &mut axes
        } else if iy.rem_euclid(MAJOR_EVERY) == 0 {
            &mut major
        } else {
            &mut minor
        };
        target.move_to(point(left, y));
        target.line_to(point(right, y));
    }

    for (path, color) in [
        (minor, MINOR_COLOR),
        (major, MAJOR_COLOR),
        (axes, AXIS_COLOR),
    ] {
        if let Ok(path) = path.build() {
            window.paint_path(path, rgb(color));
        }
    }

    // Origin marker at world (0, 0).
    let origin = camera.world_to_window(WorldPoint::default(), center);
    let arm = px(8.0);
    let mut marker = PathBuilder::stroke(px(1.75));
    marker.move_to(point(origin.x - arm, origin.y));
    marker.line_to(point(origin.x + arm, origin.y));
    marker.move_to(point(origin.x, origin.y - arm));
    marker.line_to(point(origin.x, origin.y + arm));
    if let Ok(path) = marker.build() {
        window.paint_path(path, rgb(ORIGIN_COLOR));
    }
}

/// Paint full-viewport horizontal and vertical reticle lines centered at `position`.
pub fn draw_reticle(position: Point<Pixels>, bounds: Bounds<Pixels>, window: &mut Window) {
    let gap = px(6.0);
    let mut lines = PathBuilder::stroke(px(1.0));

    // Horizontal segments left and right of the pointer.
    lines.move_to(point(bounds.left(), position.y));
    lines.line_to(point(position.x - gap, position.y));
    lines.move_to(point(position.x + gap, position.y));
    lines.line_to(point(bounds.right(), position.y));

    // Vertical segments above and below the pointer.
    lines.move_to(point(position.x, bounds.top()));
    lines.line_to(point(position.x, position.y - gap));
    lines.move_to(point(position.x, position.y + gap));
    lines.line_to(point(position.x, bounds.bottom()));

    if let Ok(path) = lines.build() {
        window.paint_path(path, rgba(0x7aa2f766));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_spacing_stays_readable_across_zoom_range() {
        for scale in [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 8.0, 64.0] {
            let screen = grid_spacing(scale) * scale;
            assert!(
                (MIN_SCREEN_STEP..=MAX_SCREEN_STEP).contains(&screen),
                "scale={scale}, screen={screen}"
            );
        }
    }
}
