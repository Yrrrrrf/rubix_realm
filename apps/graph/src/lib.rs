mod controls;
mod graph;
mod layout;
mod paint;
mod vault;
use std::sync::Arc;

use gpui::{
    App, Bounds, Context, CursorStyle, Entity, FocusHandle, Pixels, Point, Window, prelude::*,
};
use gwa_canvas::{Camera, CanvasHost, Viewport, WorldBounds, WorldPoint, viewport_center};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, LineInput, Zoomable};

use graph::{Graph, Id};
use layout::Layout;

struct Press {
    start: Point<Pixels>,
    target: Option<Id>,
    origin: WorldPoint,
    moved: bool,
}

struct Local {
    root: Id,
    depth: usize,
    global_camera: Camera,
}

pub struct GraphApp {
    focus: FocusHandle,
    search: Entity<LineInput>,
    zoom: Zoom,
    pub viewport: Viewport,
    graph: Arc<Graph>,
    revision: u64,
    depth_scroll: f32,
    loading: bool,
    error: Option<String>,
    layout: Layout,
    visible: Vec<bool>,
    local: Option<Local>,
    selected: Option<Id>,
    press: Option<Press>,
    paused: bool,
    labels: bool,
    frame_pending: bool,
    opening_camera: Option<Camera>,
}

impl GraphApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let graph = Graph::demo();
        let layout = Layout::new(&graph);
        let mut viewport = Viewport::default();
        viewport.show_grid = false;
        viewport.show_reticle = false;
        let search = cx.new(|cx| {
            LineInput::new("search", "GraphSearch", "Find a topic…", String::new(), cx).dark()
        });
        cx.observe_window_activation(window, |app, window, cx| {
            if !window.is_window_active() {
                app.primary_end(None);
                app.viewport.drag_anchor = None;
                cx.notify();
            }
        })
        .detach();
        Self {
            focus,
            search,
            zoom: Zoom::default(),
            viewport,
            visible: vec![true; graph.nodes.len()],
            graph: Arc::new(graph),
            revision: 0,
            depth_scroll: 0.,
            loading: false,
            error: None,
            layout,
            local: None,
            selected: None,
            press: None,
            paused: false,
            labels: true,
            frame_pending: false,
            opening_camera: None,
        }
    }

    pub fn selected_label(&self) -> Option<&str> {
        self.selected.map(|i| self.graph.nodes[i].label.as_str())
    }
    pub fn visible_count(&self) -> usize {
        self.visible.iter().filter(|&&v| v).count()
    }
    pub fn node_position(&self, label: &str) -> Option<WorldPoint> {
        self.graph
            .nodes
            .iter()
            .position(|n| n.label == label)
            .map(|i| self.layout.bodies[i].pos)
    }

    fn fit(&mut self) {
        let bounds = WorldBounds::from_points(
            self.layout
                .bodies
                .iter()
                .enumerate()
                .filter(|(i, _)| self.visible[*i])
                .map(|(_, b)| b.pos),
        );
        self.viewport.fit_drawing(bounds);
    }

    fn localize(&mut self, root: Id, depth: usize) {
        self.depth_scroll = 0.;
        let global_camera = self
            .local
            .as_ref()
            .map_or(self.viewport.camera, |l| l.global_camera);
        self.opening_camera = None;
        self.local = Some(Local {
            root,
            depth,
            global_camera,
        });
        self.selected = Some(root);
        self.visible = self.graph.neighborhood(root, depth);
        self.fit();
    }

    pub fn neighborhood_depth(&self) -> usize {
        self.local.as_ref().map_or(0, |l| l.depth)
    }

    fn set_depth(&mut self, depth: usize) {
        if depth == 0 {
            self.global();
        } else if let Some(root) = self.local.as_ref().map(|l| l.root).or(self.selected) {
            self.localize(root, depth);
        }
    }

    fn global(&mut self) {
        self.depth_scroll = 0.;
        if let Some(local) = self.local.take() {
            self.visible.fill(true);
            self.viewport.camera = local.global_camera;
        }
    }

    fn reveal(&mut self, i: Id) {
        self.depth_scroll = 0.;
        if !self.visible[i] {
            self.global();
        }
        self.opening_camera = None;
        self.selected = Some(i);
        let p = self.layout.bodies[i].pos;
        let camera = &mut self.viewport.camera;
        camera.pan = WorldPoint::new(-camera.scale * p.x, -camera.scale * p.y);
    }

    fn toggle_pin(&mut self) {
        if let Some(i) = self.selected {
            self.revision += 1;
            let b = &mut self.layout.bodies[i];
            b.pinned = !b.pinned;
            let pos = b.pos;
            self.layout.place(i, pos);
        }
    }

    fn replace_graph(&mut self, graph: Graph, layout: Layout) {
        self.revision += 1;
        self.depth_scroll = 0.;
        self.local = None;
        self.selected = None;
        self.press = None;
        self.visible = vec![true; graph.nodes.len()];
        self.graph = Arc::new(graph);
        self.layout = layout;
        self.paused = false;
        self.error = None;
        self.fit();
        self.opening_camera = Some(self.viewport.camera);
    }

    fn open_folder(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = None;
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let result = match paths.await {
                Ok(Ok(Some(paths))) if !paths.is_empty() => {
                    cx.background_spawn(async move {
                        vault::load(&paths[0]).map(|graph| {
                            let layout = Layout::new(&graph);
                            Some((graph, layout))
                        })
                    })
                    .await
                }
                Ok(Err(e)) => Err(e.to_string()),
                _ => Ok(None),
            };
            _ = this.update(cx, |app, cx| {
                app.loading = false;
                match result {
                    Ok(Some((graph, layout))) => app.replace_graph(graph, layout),
                    Ok(None) => {}
                    Err(e) => app.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn animate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.frame_pending || self.paused || !self.layout.awake() {
            return;
        }
        self.frame_pending = true;
        let weak = cx.weak_entity();
        window.on_next_frame(move |_, cx| {
            _ = weak.update(cx, |app, cx| {
                let revision = app.revision;
                let held = app.press.as_ref().and_then(|p| p.target);
                let graph = app.graph.clone();
                let mut layout = app.layout.clone();
                // At most one batch in flight. Never apply a pre-drag snapshot after a gesture.
                cx.spawn(async move |this, cx| {
                    let mut next = cx
                        .background_spawn(async move {
                            for _ in 0..2 {
                                layout.step(&graph, held);
                            }
                            layout
                        })
                        .await;
                    _ = this.update(cx, |app, cx| {
                        app.frame_pending = false;
                        if !app.paused && revision == app.revision {
                            // A drag can span many batches. Keep the current pointer
                            // position while accepting the neighbors' motion.
                            if let Some(i) = held
                                && app.press.as_ref().is_some_and(|p| p.moved)
                            {
                                next.place(i, app.layout.bodies[i].pos);
                            }
                            app.layout = next;
                            // Keep the initial layout in frame until the user navigates.
                            if app.opening_camera == Some(app.viewport.camera)
                                && app.press.is_none()
                            {
                                app.fit();
                                app.opening_camera =
                                    app.layout.awake().then_some(app.viewport.camera);
                            } else {
                                app.opening_camera = None;
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            });
        });
    }

    fn hover(&self) -> Option<Id> {
        if let Some(press) = &self.press {
            return press.target;
        }
        self.pick(self.viewport.preview_world(self.viewport.bounds()?)?)
    }
}

impl CanvasHost for GraphApp {
    fn viewport(&self) -> &Viewport {
        &self.viewport
    }
    fn viewport_mut(&mut self) -> &mut Viewport {
        &mut self.viewport
    }
    fn focus_canvas(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }
    fn canvas_ready(&mut self) {
        self.fit();
        self.opening_camera = Some(self.viewport.camera);
    }
    fn canvas_background(&self) -> u32 {
        paint::BACKGROUND
    }
    fn canvas_cursor(&self) -> CursorStyle {
        if self.press.is_some() {
            CursorStyle::ClosedHand
        } else if self.hover().is_some() {
            CursorStyle::PointingHand
        } else {
            CursorStyle::OpenHand
        }
    }
    fn wants_hover_preview(&self) -> bool {
        true
    }
    fn on_canvas_click(&mut self, world: WorldPoint, window: &mut Window, cx: &mut Context<Self>) {
        if !self.search.read(cx).text().is_empty() {
            self.clear_search(window, cx);
        }
        self.revision += 1;
        self.opening_camera = None;
        let target = self.pick(world);
        let origin = target.map_or(self.viewport.camera.pan, |i| self.layout.bodies[i].pos);
        self.press = Some(Press {
            start: self.viewport.hover_position.unwrap(),
            target,
            origin,
            moved: false,
        });
    }
    fn primary_active(&self) -> bool {
        self.press.is_some()
    }
    fn primary_move(&mut self, pos: Point<Pixels>) {
        let Some(p) = &mut self.press else { return };
        let dx = f32::from(pos.x - p.start.x) as f64;
        let dy = f32::from(pos.y - p.start.y) as f64;
        if !p.moved && dx.hypot(dy) < 4. {
            return;
        }
        p.moved = true;
        if let Some(i) = p.target {
            let scale = self.viewport.camera.scale;
            self.layout.place(
                i,
                WorldPoint::new(p.origin.x + dx / scale, p.origin.y + dy / scale),
            );
        } else {
            self.viewport.camera.pan = WorldPoint::new(p.origin.x + dx, p.origin.y + dy);
        }
    }
    fn primary_end(&mut self, release: Option<Point<Pixels>>) {
        if let Some(pos) = release {
            self.primary_move(pos);
        }
        if let Some(p) = self.press.take() {
            self.revision += 1;
            if !p.moved && release.is_some() {
                self.depth_scroll = 0.;
                self.selected = p.target;
            }
            if p.moved && p.target.is_some() {
                self.layout.wake();
            }
        }
    }
    fn paint_canvas(
        &self,
        camera: &Camera,
        bounds: Bounds<Pixels>,
        _: Option<WorldPoint>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.draw(camera, viewport_center(bounds), bounds, window, cx);
    }
}
impl Zoomable for GraphApp {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}
pub fn bind_keys(cx: &mut App) {
    gwa_ui::bind_keys(cx);
}
pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "Graph",
            app_id: "dev.yrrrrrf.gwa.gpui.graph",
            width: 1280.,
            height: 840.,
        },
        bind_keys,
        GraphApp::new,
    );
}
