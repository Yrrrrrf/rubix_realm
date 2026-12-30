use super::*;
use gpui::{BorderStyle, Point, fill, outline, point, px, rgb, size};
use gwa_canvas::{Camera, CanvasHost, WorldBounds, viewport_center};

impl Editor {
    pub(super) fn fit(&mut self) {
        let (w, h) = self.state().board.size;
        self.viewport.fit_drawing(Some(WorldBounds {
            min: WorldPoint::default(),
            max: WorldPoint::new(w.into(), h.into()),
        }));
    }
    pub(super) fn hit(&self, p: WorldPoint) -> Option<usize> {
        self.state().board.rects().iter().position(|r| {
            p.x >= r.x as f64
                && p.x < (r.x + r.w) as f64
                && p.y >= r.y as f64
                && p.y < (r.y + r.h) as f64
        })
    }
    pub(super) fn readout(&self) -> Option<String> {
        let p = self.viewport.preview_world(self.viewport.bounds()?)?;
        let (w, h) = self.state().board.size;
        if p.x < 0. || p.y < 0. || p.x >= w as f64 || p.y >= h as f64 || self.rendering {
            return None;
        }
        let image = &self.preview.as_ref()?.image;
        let size = image.size(0);
        let (iw, ih) = (
            i32::from(size.width) as usize,
            i32::from(size.height) as usize,
        );
        let x = (p.x * iw as f64 / w as f64) as usize;
        let y = (p.y * ih as f64 / h as f64) as usize;
        let i = (y * iw + x) * 4;
        let b = image.as_bytes(0)?.get(i..i + 4)?;
        Some(format!(
            "{} , {}   •   #{:02X}{:02X}{:02X}   A {}",
            p.x as u32, p.y as u32, b[2], b[1], b[0], b[3]
        ))
    }
}
impl CanvasHost for Editor {
    fn viewport(&self) -> &Viewport {
        &self.viewport
    }
    fn viewport_mut(&mut self) -> &mut Viewport {
        &mut self.viewport
    }
    fn focus_canvas(&self, w: &mut Window, cx: &mut App) {
        self.focus.focus(w, cx);
    }
    fn canvas_ready(&mut self) {
        self.fit();
    }
    fn canvas_resized(&mut self, cx: &mut Context<Self>) {
        self.fit();
        cx.notify();
    }
    fn canvas_background(&self) -> u32 {
        0x101114
    }
    fn wants_hover_preview(&self) -> bool {
        true
    }
    fn on_canvas_click(&mut self, p: WorldPoint, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.dimensions = None;
        if let Some(i) = self.hit(p) {
            self.doc_mut().state.selected = i;
            if let Some(src) = &self.slot().source {
                let edit = &self.slot().edit;
                let rect = self.state().board.rects()[i];
                let (mut w, mut h) = src.full.dimensions();
                if edit.turns % 2 == 1 {
                    std::mem::swap(&mut w, &mut h);
                }
                if edit.zoom == 0 && (edit.contain || edit.stretch || rect.w * h == rect.h * w) {
                    self.status = "Increase Crop zoom to reframe this photo.".into();
                    return;
                }
                self.status.clear();
                self.drag = Some(Drag {
                    start: p,
                    offset: self.slot().edit.offset,
                    moved: false,
                });
            } else {
                self.choose(true, cx);
            }
        }
    }
    fn primary_active(&self) -> bool {
        self.drag.is_some()
    }
    fn primary_move(&mut self, position: Point<Pixels>) {
        let Some(bounds) = self.viewport.bounds() else {
            return;
        };
        let Some(drag) = &mut self.drag else { return };
        let current = self
            .viewport
            .camera
            .window_to_world(position, viewport_center(bounds));
        let (x, y) = (current.x - drag.start.x, current.y - drag.start.y);
        if !drag.moved && x.hypot(y) * self.viewport.camera.scale < 2. {
            return;
        }
        let first = !drag.moved;
        drag.moved = true;
        let [a, b] = drag.offset;
        let r = self.state().board.rects()[self.state().selected];
        if first {
            self.begin("Reframe");
        }
        self.edit().offset = [
            (a + 2. * x as f32 / r.w as f32).clamp(-1., 1.),
            (b + 2. * y as f32 / r.h as f32).clamp(-1., 1.),
        ];
        self.dirty = true;
    }
    fn primary_end(&mut self, _: Option<Point<Pixels>>) {
        self.dirty |= self.interactive();
        self.drag = None;
    }
    fn paint_canvas(
        &self,
        camera: &Camera,
        bounds: Bounds<Pixels>,
        _: Option<WorldPoint>,
        window: &mut Window,
        _: &mut App,
    ) {
        let board = &self.state().board;
        let rect = |r: Rect| {
            let origin = camera.world_to_window(
                WorldPoint::new(r.x.into(), r.y.into()),
                viewport_center(bounds),
            );
            Bounds::new(
                origin,
                size(
                    px((r.w as f64 * camera.scale) as f32),
                    px((r.h as f64 * camera.scale) as f32),
                ),
            )
        };
        let all = rect(Rect {
            x: 0,
            y: 0,
            w: board.size.0,
            h: board.size.1,
        });
        let area = all.intersect(&bounds);
        if area.size.width <= px(0.) || area.size.height <= px(0.) {
            return;
        }
        // Keep checkerboard work bounded by the visible viewport even at 6400%.
        window.paint_quad(fill(area, rgb(0x26282e)));
        let mut y = area.origin.y;
        let mut odd = false;
        while y < area.bottom() {
            let mut x = area.origin.x + if odd { px(12.) } else { px(0.) };
            while x < area.right() {
                let square = Bounds::new(point(x, y), size(px(12.), px(12.)));
                window.paint_quad(fill(square.intersect(&area), rgb(0x2f3138)));
                x += px(24.);
            }
            odd = !odd;
            y += px(12.);
        }
        if let Some(preview) = &self.preview {
            _ = window.paint_image(
                all,
                all,
                Default::default(),
                preview.image.clone(),
                0,
                false,
            );
        }
        for (i, r) in board.rects().into_iter().enumerate() {
            let tile = rect(r);
            let empty = board.slots[i].source.is_none();
            if empty && tile.size.width > px(44.) && tile.size.height > px(44.) {
                let c = tile.center();
                for (w, h) in [(22., 2.), (2., 22.)] {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(c.x - px(w / 2.), c.y - px(h / 2.)),
                            size(px(w), px(h)),
                        ),
                        rgb(0xc7cbd3),
                    ));
                }
            }
            if !self.focus_mode && (board.layout != Layout::Single || empty) {
                let color = if self.state().selected == i {
                    0x87ebc4
                } else {
                    0x666971
                };
                window.paint_quad(outline(tile, rgb(color), BorderStyle::Solid));
            }
        }
    }
}
