mod files;
mod model;
mod raster;
mod stage;
mod studio;
mod ui;

use gpui::{
    App, Bounds, Context, FocusHandle, PathPromptOptions, Pixels, RenderImage, Window, prelude::*,
};
use gwa_canvas::{Viewport, WorldPoint};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, Zoomable};
use model::*;
use std::{path::PathBuf, sync::Arc};

pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "Image Alchemy",
            app_id: "dev.yrrrrrf.image-alchemy",
            width: 1340.,
            height: 860.,
        },
        gwa_ui::bind_keys,
        Editor::new,
    );
}

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Adjust,
    Effects,
    History,
}
#[derive(Clone, Copy, PartialEq)]
enum Sidebar {
    Layout,
    Inspector,
}
struct Preview {
    image: Arc<RenderImage>,
    histogram: [u32; 256],
}
struct Drag {
    start: WorldPoint,
    offset: [f32; 2],
    moved: bool,
}
struct Editor {
    focus: FocusHandle,
    zoom: Zoom,
    viewport: Viewport,
    docs: Vec<Document>,
    active: usize,
    serial: usize,
    preview: Option<Preview>,
    dirty: bool,
    rendering: bool,
    busy: bool,
    before: bool,
    panel: Panel,
    compact_panel: Option<Sidebar>,
    drag: Option<Drag>,
    slider: Option<(usize, Bounds<Pixels>)>,
    dimensions: Option<(usize, [String; 2])>,
    status: String,
    gallery: Option<studio::Gallery>,
    gallery_busy: bool,
    sample_art: Arc<RenderImage>,
    help: bool,
    focus_mode: bool,
    export_menu: bool,
    format: &'static str,
    lock_ratio: bool,
    replace_digits: bool,
}
impl Zoomable for Editor {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}

enum Input {
    Images(Vec<Slot>),
    Project(Box<Board>, String),
}

impl Editor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |s, cx| {
                if s.busy {
                    return false;
                }
                if !s.docs.iter().any(|d| d.saved != d.state.revision) {
                    return true;
                }
                s.confirm_close(true, window, cx);
                false
            })
            .unwrap_or(true)
        });
        let mut viewport = Viewport::default();
        viewport.show_grid = false;
        viewport.show_reticle = false;
        let mut editor = Self {
            focus,
            zoom: Zoom::default(),
            viewport,
            docs: vec![Document::new("Untitled 1".into(), Board::default())],
            active: 0,
            serial: 1,
            preview: None,
            dirty: true,
            rendering: false,
            busy: false,
            before: false,
            panel: Panel::Adjust,
            compact_panel: None,
            drag: None,
            slider: None,
            dimensions: None,
            status: String::new(),
            gallery: None,
            gallery_busy: false,
            sample_art: studio::texture(studio::dusk(480)),
            help: false,
            focus_mode: false,
            export_menu: false,
            format: "PNG",
            lock_ratio: true,
            replace_digits: true,
        };
        if !cfg!(test) {
            let paths = std::env::args_os()
                .skip(1)
                .map(PathBuf::from)
                .collect::<Vec<_>>();
            if !paths.is_empty() {
                editor.load(paths, false, cx);
            }
        }
        editor
    }
    fn doc(&self) -> &Document {
        &self.docs[self.active]
    }
    fn doc_mut(&mut self) -> &mut Document {
        &mut self.docs[self.active]
    }
    fn state(&self) -> &State {
        &self.doc().state
    }
    fn slot(&self) -> &Slot {
        &self.state().board.slots[self.state().selected]
    }
    fn edit(&mut self) -> &mut Edit {
        let s = &mut self.doc_mut().state;
        &mut s.board.slots[s.selected].edit
    }
    fn begin(&mut self, label: impl Into<String>) {
        self.before = false;
        self.doc_mut().begin(label);
        self.dirty = true;
        self.status.clear();
    }
    fn select_tab(&mut self, i: usize) {
        self.active = i;
        self.help = false;
        self.export_menu = false;
        self.focus_mode = false;
        self.drag = None;
        self.slider = None;
        self.dimensions = None;
        self.before = false;
        self.status.clear();
        self.dirty = true;
        self.fit();
    }
    fn add_tab(&mut self) {
        self.serial += 1;
        self.docs.push(Document::new(
            format!("Untitled {}", self.serial),
            Board::default(),
        ));
        self.select_tab(self.docs.len() - 1);
    }
    fn close(&mut self) {
        self.docs.remove(self.active);
        if self.docs.is_empty() {
            self.add_tab();
        } else {
            self.select_tab(self.active.min(self.docs.len() - 1));
        }
    }
    fn confirm_close(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !all && self.doc().saved == self.state().revision {
            self.close();
            return;
        }
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            if all {
                "Discard unsaved projects and quit?"
            } else {
                "Discard unsaved project?"
            },
            Some("Save a project to keep the original photos and edits."),
            &["Cancel", "Discard"],
            cx,
        );
        self.busy = true;
        cx.spawn_in(window, async move |this, cx| {
            let discard = matches!(answer.await, Ok(1));
            _ = this.update_in(cx, |s, window, cx| {
                s.busy = false;
                if discard {
                    if all {
                        window.remove_window();
                    } else {
                        s.close();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn open(&mut self, cx: &mut Context<Self>) {
        self.choose(false, cx);
    }
    fn choose(&mut self, replace: bool, cx: &mut Context<Self>) {
        self.dimensions = None;
        self.export_menu = false;

        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: !replace || self.slot().source.is_none(),
            prompt: Some(
                if !replace {
                    "Open photos or project"
                } else if self.slot().source.is_some() {
                    "Replace selected photo"
                } else {
                    "Add photos"
                }
                .into(),
            ),
        });
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = prompt.await;
            _ = this.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Ok(Ok(Some(paths))) => s.load(paths, replace, cx),
                    Ok(Ok(None)) => {}
                    _ => s.status = "File dialog unavailable. Drop files onto the window.".into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn load(&mut self, paths: Vec<PathBuf>, replace: bool, cx: &mut Context<Self>) {
        if paths.is_empty() || self.busy {
            return;
        }
        let b = &self.state().board;
        let available = if !replace {
            9
        } else if self.slot().source.is_some() {
            1
        } else {
            b.slots[self.state().selected..b.rects().len()]
                .iter()
                .take_while(|s| s.source.is_none())
                .count()
        };
        if paths.len() > available {
            self.status = if replace {
                format!("Only {available} consecutive empty cells here. Select fewer photos.")
            } else {
                "Choose up to nine photos for a collage.".into()
            };
            return;
        }
        self.busy = true;
        self.status = "Opening…".into();
        let task = cx.background_spawn(async move {
            if paths.len() == 1 && files::project(&paths[0]) {
                files::open_project(&paths[0]).map(|b| {
                    Input::Project(
                        Box::new(b),
                        paths[0]
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    )
                })
            } else {
                paths
                    .iter()
                    .map(|p| files::load(p))
                    .collect::<anyhow::Result<Vec<_>>>()
                    .map(Input::Images)
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            _ = this.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Ok(Input::Project(board, name)) => {
                        if s.welcome() && s.doc().future.is_empty() {
                            s.docs.remove(s.active);
                        }
                        s.docs.push(Document::new(name, *board));
                        s.select_tab(s.docs.len() - 1);
                    }
                    Ok(Input::Images(slots)) => s.import_images(slots, replace),
                    Err(e) => s.status = format!("{e:#}"),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn import_images(&mut self, slots: Vec<Slot>, replace: bool) {
        if !replace && (!self.welcome() || !self.doc().future.is_empty()) {
            self.add_tab();
        }
        if self.welcome() && slots.len() == 1 {
            self.doc_mut().name = slots[0].name.clone();
        }
        self.begin("Import images");
        let state = &mut self.doc_mut().state;
        if replace {
            for (slot, photo) in state.board.slots[state.selected..].iter_mut().zip(slots) {
                *slot = photo;
            }
        } else {
            state.board.insert(state.selected, slots);
        }
        self.fit();
        self.panel = Panel::Adjust;
        self.dimensions = None;
        self.help = false;
        self.export_menu = false;
    }
    fn save(&mut self, project: bool, cx: &mut Context<Self>) {
        self.export_menu = false;
        let dir = std::env::home_dir().unwrap_or_default();
        let stem = std::path::Path::new(&self.doc().name)
            .file_stem()
            .and_then(|v| v.to_str())
            .unwrap_or("Studio");
        let suggested = if project {
            format!("{stem}.alchemy")
        } else {
            format!("{stem}-edited.{}", self.format.to_lowercase())
        };
        let prompt = cx.prompt_for_new_path(&dir, Some(&suggested));
        let board = self.state().board.clone();
        self.busy = true;
        self.status = if project {
            "Saving project…"
        } else {
            "Exporting… "
        }
        .into();
        cx.spawn(async move |this, cx| {
            let result = match prompt.await {
                Ok(Ok(Some(path))) => {
                    cx.background_spawn(async move {
                        files::save(&path, &board, project)?;
                        Ok(Some(path))
                    })
                    .await
                }
                Ok(Ok(None)) => Ok(None),
                _ => Err(anyhow::anyhow!("Save dialog unavailable")),
            };
            _ = this.update(cx, |s, cx| {
                s.busy = false;
                s.status = match result {
                    Ok(Some(path)) => {
                        if project {
                            s.doc_mut().saved = s.state().revision;
                            s.doc_mut().name = path
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                        }
                        format!("Saved {}", path.display())
                    }
                    Ok(None) => String::new(),
                    Err(e) => format!("{e:#}"),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn interactive(&self) -> bool {
        self.slider.is_some() || self.drag.as_ref().is_some_and(|d| d.moved)
    }

    // Only one preview job runs at a time. Edits made during rendering are
    // coalesced into the next snapshot, including tab switches and undo.
    fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        if self.rendering || !self.dirty {
            return;
        }
        self.dirty = false;
        self.rendering = true;
        let board = self.state().board.clone();
        let before = self.before;
        let draft = self.interactive();
        let task = cx.background_spawn(async move {
            let quality = if draft {
                raster::Quality::Draft
            } else {
                raster::Quality::Preview
            };
            let img = raster::compose(&board, quality, before);
            let histogram = raster::histogram(&img);

            Preview {
                histogram,
                image: studio::texture(img),
            }
        });
        cx.spawn(async move |this, cx| {
            let preview = task.await;
            _ = this.update(cx, |s, cx| {
                s.rendering = false;
                if (!s.dirty || (draft && s.interactive()))
                    && let Some(old) = s.preview.replace(preview)
                {
                    cx.drop_image(old.image, None);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
