//! All picking and drawing use the same screen-space radii.
use crate::{GraphApp, graph::Id};
use gpui::{
    App, Bounds, PathBuilder, Pixels, Point, TextAlign, TextRun, Window, fill, point, px, rgb, size,
};
use gwa_canvas::{Camera, WorldPoint};
use gwa_ui::dp;

pub const BACKGROUND: u32 = 0x10131c;
pub const COLORS: [u32; 6] = [0xf9a575, 0xac98ff, 0x65d9b5, 0x79bcff, 0xf4cb70, 0xf58eaf];

fn disc(window: &mut Window, p: Point<Pixels>, r: Pixels, color: u32) {
    let rect = Bounds::new(p - point(r, r), size(r * 2., r * 2.));
    window.paint_quad(fill(rect, rgb(color)).corner_radii(r));
}

impl GraphApp {
    fn radius(&self, i: Id) -> f64 {
        let links = self.graph.nodes[i].incoming.len() as f64;
        ((5.5 + links.sqrt() * 3.) * self.viewport.camera.scale.sqrt()).clamp(3., 24.)
    }

    pub(super) fn pick(&self, world: WorldPoint) -> Option<Id> {
        self.layout
            .bodies
            .iter()
            .enumerate()
            .filter(|(i, _)| self.visible[*i])
            .filter_map(|(i, b)| {
                let d = (b.pos.x - world.x).hypot(b.pos.y - world.y) * self.viewport.camera.scale;
                (d <= self.radius(i) + 4.).then_some((i, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub(super) fn draw(
        &self,
        camera: &Camera,
        center: WorldPoint,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Show the entire neighborhood at rest, including second and third hops.
        let focus = self
            .hover()
            .or(self.selected.filter(|_| self.local.is_none()));
        let points: Vec<_> = self
            .layout
            .bodies
            .iter()
            .map(|b| camera.world_to_window(b.pos, center))
            .collect();
        let mut neighbors = vec![false; points.len()];
        if let Some(i) = focus {
            neighbors[i] = true;
            for j in self.graph.nodes[i].neighbors() {
                neighbors[j] = true;
            }
        }
        for highlighted in [false, true] {
            let mut path = PathBuilder::stroke(px(if highlighted { 1.8 } else { 1.1 }));
            let mut any = false;
            for &(a, b) in &self.graph.edges {
                let linked = focus == Some(a) || focus == Some(b);
                if !self.visible[a] || !self.visible[b] || linked != highlighted {
                    continue;
                }
                path.move_to(points[a]);
                path.line_to(points[b]);
                any = true;
            }
            if any && let Ok(path) = path.build() {
                let color = if highlighted {
                    0xa899ee
                } else if focus.is_some() {
                    0x232937
                } else {
                    0x424c64
                };
                window.paint_path(path, rgb(color));
            }
        }
        let mut occupied = Vec::new();
        let mut labels = Vec::new();
        for (i, n) in self.graph.nodes.iter().enumerate() {
            let p = points[i];
            if !self.visible[i] || !bounds.dilate(px(32.)).contains(&p) {
                continue;
            }
            let r = px(self.radius(i) as f32);
            let active = focus == Some(i) || self.selected == Some(i);
            let dim = focus.is_some() && !neighbors[i] && !active;
            let color = if dim { 0x414859 } else { COLORS[n.group] };
            if active {
                disc(window, p, r + px(5.), 0xeceaff);
                disc(window, p, r + px(3.), BACKGROUND);
            }
            disc(window, p, r, color);
            if self.graph.vault.is_some() && n.path.is_none() {
                disc(window, p, r * 0.72, BACKGROUND);
            }
            if self.layout.bodies[i].pinned {
                disc(window, p, r * 0.44, BACKGROUND);
            }
            let padding = r + px(3.);
            occupied.push(Bounds::new(
                p - point(padding, padding),
                size(padding * 2., padding * 2.),
            ));
            if active
                || (self.labels && !dim && (neighbors[i] || camera.scale > 0.34 || n.degree() >= 7))
            {
                labels.push(i);
            }
        }

        // Place the focused label first, then hubs. Try both sides before hiding crowded text.
        labels.sort_by_key(|&i| {
            std::cmp::Reverse((
                focus == Some(i),
                self.selected == Some(i),
                self.graph.nodes[i].degree(),
            ))
        });
        for i in labels {
            let node = &self.graph.nodes[i];
            let important = focus == Some(i) || self.selected == Some(i);
            let hub = node.degree() >= 7;
            let font_size =
                dp(if important || hub { 14. } else { 12. }).to_pixels(window.rem_size());
            let height = font_size * 1.35;
            let run = TextRun {
                len: node.label.len(),
                font: window.text_style().font(),
                color: rgb(if important {
                    0xffffff
                } else if hub {
                    COLORS[node.group]
                } else {
                    0xc0c9dc
                })
                .into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line =
                window
                    .text_system()
                    .shape_line(node.label.clone().into(), font_size, &[run], None);
            let p = points[i];
            let gap = px(self.radius(i) as f32 + 7.);
            let left = (p.x - line.width / 2.)
                .min(bounds.right() - line.width - px(4.))
                .max(bounds.left() + px(4.));
            let options = [p.y + gap, p.y - gap - height]
                .map(|y| Bounds::new(point(left, y), size(line.width, height)));
            let fits = |rect: &Bounds<Pixels>| {
                rect.top() >= bounds.top() && rect.bottom() <= bounds.bottom()
            };
            let best = options.iter().find(|rect| {
                fits(rect)
                    && !occupied
                        .iter()
                        .any(|other| rect.dilate(px(2.)).intersects(other))
            });
            let Some(rect) = best.or_else(|| {
                if important {
                    options.iter().find(|r| fits(r))
                } else {
                    None
                }
            }) else {
                continue;
            };
            occupied.push(rect.dilate(px(2.)));
            window.paint_quad(fill(rect.dilate(px(2.)), rgb(BACKGROUND)).corner_radii(px(3.)));
            _ = line.paint(rect.origin, height, TextAlign::Left, None, window, cx);
        }
    }
}
