//! Screen-space projection, flattening, and painting for the Bézier tool.

use gpui::{
    Bounds, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, StrokeOptions, Window, point, px,
    rgb,
};
use gwa_canvas::{Camera, viewport_center};
use gwa_ui::dp;

use crate::curve::{Chain, MAX_POINTS, Vertex, flatten};

const FLATTEN_TOLERANCE: f64 = 0.3;

fn stroke(width: Pixels) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width.into(),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..StrokeOptions::default()
    }))
}

fn project_points(
    points: &[Vertex],
    camera: &Camera,
    center: Vertex,
    out: &mut [Vertex; MAX_POINTS],
) -> usize {
    for (&vertex, slot) in points.iter().zip(out.iter_mut()) {
        *slot = camera.world_to_window_f64(vertex, center);
    }
    points.len()
}

fn hull_intersects(projected: &[Vertex], bounds: Bounds<Pixels>, margin: f64) -> bool {
    let Some(&first) = projected.first() else {
        return false;
    };
    let (mut min_x, mut max_x) = (first.x, first.x);
    let (mut min_y, mut max_y) = (first.y, first.y);
    for &p in &projected[1..] {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let left = f64::from(f32::from(bounds.left())) - margin;
    let right = f64::from(f32::from(bounds.right())) + margin;
    let top = f64::from(f32::from(bounds.top())) - margin;
    let bottom = f64::from(f32::from(bounds.bottom())) + margin;
    max_x >= left && min_x <= right && max_y >= top && min_y <= bottom
}

fn append_projected_segment(path: &mut PathBuilder, projected: &[Vertex]) {
    path.move_to(point(px(projected[0].x as f32), px(projected[0].y as f32)));
    flatten(projected, FLATTEN_TOLERANCE, |vertex| {
        path.line_to(point(px(vertex.x as f32), px(vertex.y as f32)));
    });
}

pub fn draw(
    chain: &Chain,
    preview_end: Option<Vertex>,
    camera: &Camera,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let rem = window.rem_size();
    let center = viewport_center(bounds);

    // 1. Endpoint preview (painted beneath committed strokes so committed geometry stays legible).
    if let Some(end) = preview_end.filter(|_| chain.ready_to_preview()) {
        let draft = chain.draft();
        let mut world = [Vertex::default(); MAX_POINTS];
        world[..draft.len()].copy_from_slice(draft);
        world[draft.len()] = end;

        let mut projected = [Vertex::default(); MAX_POINTS];
        let len = project_points(&world[..=draft.len()], camera, center, &mut projected);
        let width = dp(1.25).to_pixels(rem);
        let margin = f64::from(f32::from(width)) + 2.0;
        if hull_intersects(&projected[..len], bounds, margin) {
            let mut path = stroke(width);
            append_projected_segment(&mut path, &projected[..len]);
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(0x72866f));
            }
        }
    }

    // 2. Committed segments.
    let stroke_width = dp(2.5).to_pixels(rem);
    let margin = f64::from(f32::from(stroke_width)) + 2.0;
    let mut committed = stroke(stroke_width);
    let mut drew_segment = false;
    let mut projected = [Vertex::default(); MAX_POINTS];
    for segment in chain.segments() {
        let len = project_points(segment, camera, center, &mut projected);
        if hull_intersects(&projected[..len], bounds, margin) {
            append_projected_segment(&mut committed, &projected[..len]);
            drew_segment = true;
        }
    }
    if drew_segment && let Ok(path) = committed.build() {
        window.paint_path(path, rgb(0xb4ec68));
    }

    // 3. Point markers for explicitly placed points.
    if chain.placed_count() == 0 {
        return;
    }
    let radius = dp(4.).to_pixels(rem);
    let marker_margin = f64::from(f32::from(radius)) + 2.0;
    let mut anchors = PathBuilder::stroke(dp(1.5).to_pixels(rem));
    let mut handles = PathBuilder::stroke(dp(1.5).to_pixels(rem));
    let mut drew_anchor = false;
    let mut drew_handle = false;
    for (vertex, anchor) in chain.placed_points() {
        let screen = camera.world_to_window_f64(vertex, center);
        if !hull_intersects(&[screen], bounds, marker_margin) {
            continue;
        }
        let pos = point(px(screen.x as f32), px(screen.y as f32));
        if anchor {
            anchors.move_to(point(pos.x, pos.y - radius));
            anchors.line_to(point(pos.x + radius, pos.y));
            anchors.line_to(point(pos.x, pos.y + radius));
            anchors.line_to(point(pos.x - radius, pos.y));
            anchors.close();
            drew_anchor = true;
        } else {
            handles.move_to(point(pos.x - radius, pos.y));
            handles.line_to(point(pos.x + radius, pos.y));
            handles.move_to(point(pos.x, pos.y - radius));
            handles.line_to(point(pos.x, pos.y + radius));
            drew_handle = true;
        }
    }
    if drew_anchor && let Ok(path) = anchors.build() {
        window.paint_path(path, rgb(0xcbbbff));
    }
    if drew_handle && let Ok(path) = handles.build() {
        window.paint_path(path, rgb(0xb396f4));
    }
}
