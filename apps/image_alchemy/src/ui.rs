mod guidance;
use super::*;
use gpui::{
    Div, ExternalPaths, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Stateful,
    canvas, div, fill, point, px, relative, rgb, size,
};
use guidance::{art, layout_icon, tip};
use gwa_ui::{app_root, dp};
use std::{cell::Cell, rc::Rc};

const BASE: u32 = 0x121316;
const PANEL: u32 = 0x1b1d22;
const CONTROL: u32 = 0x2a2d34;
const TEXT: u32 = 0xe7e9ee;
const MUTED: u32 = 0xa2a7b5;
const MINT: u32 = 0x8ae8c3;
const SLIDERS: [&str; 13] = [
    "Exposure",
    "Brightness",
    "Contrast",
    "Highlights",
    "Shadows",
    "Saturation",
    "Warmth",
    "Gamma",
    "Tint",
    "Grain",
    "Vignette",
    "Crop zoom",
    "Spacing",
];

fn row() -> Div {
    div().flex().items_center().gap(dp(6.))
}
fn column() -> Div {
    div().flex().flex_col().gap(dp(8.))
}
fn label(text: impl Into<String>) -> Div {
    div()
        .text_size(dp(11.))
        .text_color(rgb(MUTED))
        .child(text.into())
}
fn heading(text: &'static str) -> Div {
    label(text)
        .mt(dp(9.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
}
fn button(
    cx: &mut Context<Editor>,
    text: impl Into<String>,
    active: bool,
    run: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Stateful<Div> {
    let text = text.into();
    let selector = text.clone();
    div()
        .id(gpui::SharedString::from(text.clone()))
        .debug_selector(move || selector.clone())
        .flex()
        .items_center()
        .justify_center()
        .h(dp(29.))
        .px(dp(9.))
        .rounded(dp(6.))
        .text_size(dp(12.))
        .whitespace_nowrap()
        .cursor_pointer()
        .bg(rgb(if active { MINT } else { CONTROL }))
        .text_color(rgb(if active { BASE } else { TEXT }))
        .hover(move |s| s.bg(rgb(if active { 0xaff4d8 } else { 0x40444f })))
        .when(!text.is_empty(), |v| v.child(text))
        .on_click(cx.listener(move |s, _, w, cx| {
            if !s.busy {
                s.slider = None;
                s.drag = None;
                run(s, w, cx);
                cx.notify();
            }
        }))
}

impl Editor {
    fn travel(&mut self, steps: isize) {
        let old = self.state().board.size;
        for _ in 0..steps.unsigned_abs() {
            if steps < 0 {
                self.doc_mut().undo();
            } else {
                self.doc_mut().redo();
            }
        }
        if old != self.state().board.size {
            self.fit();
        }
        self.dirty = true;
        self.before = false;
        self.dimensions = None;
        self.export_menu = false;
        if self.welcome() {
            self.focus_mode = false;
        }
        self.status.clear();
    }
    fn remove(&mut self) {
        if self.slot().source.is_some() {
            self.begin("Remove image");
            let st = &mut self.doc_mut().state;
            st.board.slots[st.selected] = Slot::default();
        }
    }
    fn compare(&mut self) {
        self.before = !self.before;
        self.dirty = true;
    }
    fn zoom_by(&mut self, factor: f64) {
        if let Some(b) = self.viewport.bounds() {
            self.viewport
                .camera
                .zoom_at(b.center(), gwa_canvas::viewport_center(b), factor);
        }
    }
    fn keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.drag.is_some() || self.slider.is_some() {
            return;
        }
        let k = &event.keystroke;
        let key = k.key.as_str();
        if key == "f1" {
            self.help = !self.help;
            self.dimensions = None;
            self.export_menu = false;
        } else if self.help {
            if key == "escape" {
                self.help = false;
            }
        } else if let Some((i, dims)) = &mut self.dimensions {
            match key {
                "backspace" => {
                    dims[*i].pop();
                    self.replace_digits = false;
                    self.sync_ratio();
                }
                "escape" => self.dimensions = None,
                "enter" => self.resize(),
                "tab" | "left" | "right" => {
                    *i = 1 - *i;
                    self.replace_digits = true;
                }
                _ if key.len() == 1
                    && key.as_bytes()[0].is_ascii_digit()
                    && (self.replace_digits || dims[*i].len() < 5) =>
                {
                    if self.replace_digits {
                        dims[*i].clear();
                        self.replace_digits = false;
                    }
                    dims[*i].push_str(key);
                    self.sync_ratio();
                }
                _ => {}
            }
        } else if k.modifiers.control || k.modifiers.platform {
            match key {
                "o" => self.open(cx),
                "s" if !self.welcome() => self.save(k.modifiers.shift, cx),
                "n" => self.add_tab(),
                "w" => self.confirm_close(false, window, cx),
                "r" => self.remove(),
                "z" if !k.modifiers.shift => self.travel(-1),
                "y" | "z" => self.travel(1),
                _ => {
                    if let Ok(i) = key.parse::<usize>()
                        && i > 0
                        && i <= self.docs.len()
                    {
                        self.select_tab(i - 1);
                    } else {
                        return;
                    }
                }
            }
        } else {
            match key {
                "escape" => {
                    self.export_menu = false;
                    self.before = false;
                    self.focus_mode = false;
                    self.dirty = true;
                }
                "v" if !self.welcome() => self.focus_mode = !self.focus_mode,
                "f" => self.fit(),
                "b" if !self.welcome() => self.compare(),
                "delete" => self.remove(),
                "=" | "+" => self.zoom_by(1.25),
                "-" => self.zoom_by(0.8),
                "0" => self.viewport.reset_zoom(),
                _ => return,
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn resize(&mut self) {
        let Some((_, [w, h])) = &self.dimensions else {
            return;
        };
        let size = (w.parse().unwrap_or(0), h.parse().unwrap_or(0));
        if !files::valid_size(size) || size.0.min(size.1) < 6 {
            self.status = "Choose 6–16384 px per side, up to 48 MP".into();
            return;
        }
        self.dimensions = None;
        self.begin("Resize canvas");
        self.doc_mut().state.board.size = size;
        self.fit();
    }
    fn reset_slider(&mut self, i: usize) {
        self.begin(format!("Reset {}", SLIDERS[i]));
        match i {
            9 => self.edit().grain = 0,
            10 => self.edit().vignette = 0,
            11 => {
                self.edit().zoom = 0;
                self.edit().offset = [0.; 2];
            }
            12 => self.doc_mut().state.board.gap = 0,
            _ => self.edit().tone[i] = 0,
        }
    }
    fn set_slider(&mut self, x: Pixels) {
        let Some((i, b)) = self.slider else { return };
        let t = (f32::from(x - b.origin.x) / f32::from(b.size.width)).clamp(0., 1.);
        match i {
            9 => self.edit().grain = (t * 100.).round() as u16,
            10 => self.edit().vignette = (t * 100.).round() as u16,
            11 => self.edit().zoom = (t * 400.).round() as u16,
            12 => self.doc_mut().state.board.gap = (t * 256.).round() as u32,
            _ => self.edit().tone[i] = (t * 200.).round() as i16 - 100,
        }
        self.dirty = true;
    }
    fn slider_control(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let e = &self.slot().edit;
        let (value, max, min) = match i {
            9 => (e.grain as i32, 100, 0),
            10 => (e.vignette as i32, 100, 0),
            11 => (e.zoom as i32, 400, 0),
            12 => (self.state().board.gap as i32, 256, 0),
            _ => (e.tone[i] as i32, 100, -100),
        };
        let t = (value - min) as f32 / (max - min) as f32;
        let bounds = Rc::new(Cell::new(None));
        let track = bounds.clone();
        let name = SLIDERS[i];
        column()
            .gap_0()
            .child(
                row().justify_between().child(name).child(
                    label(if i == 11 {
                        format!("{}%", 100 + value)
                    } else {
                        value.to_string()
                    })
                    .text_color(rgb(if value == 0 { MUTED } else { MINT }))
                    .px(dp(5.))
                    .id(("reset", i))
                    .debug_selector(move || format!("reset-{name}"))
                    .cursor_pointer()
                    .hover(|v| v.bg(rgb(CONTROL)))
                    .tooltip(tip(format!("Reset {name}")))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !s.busy && value != 0 {
                            s.reset_slider(i);
                            cx.notify();
                        }
                    })),
                ),
            )
            .child(
                div()
                    .id(("slider", i))
                    .debug_selector(move || name.into())
                    .w_full()
                    .h(dp(17.))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                            if !s.busy
                                && let Some(b) = bounds.get()
                            {
                                s.begin(name);
                                s.slider = Some((i, b));
                                s.set_slider(event.position.x);
                                cx.notify();
                            }
                        }),
                    )
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |b, _, window, _| {
                                track.set(Some(b));
                                let y = b.center().y;
                                let x = b.origin.x + b.size.width * t;
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(b.origin.x, y - px(1.)),
                                        size(b.size.width, px(2.)),
                                    ),
                                    rgb(0x4b505b),
                                ));
                                let start = if min == 0 { b.origin.x } else { b.center().x };
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(x.min(start), y - px(1.)),
                                        size((x - start).abs(), px(2.)),
                                    ),
                                    rgb(MINT),
                                ));
                                window.paint_quad(
                                    fill(
                                        Bounds::new(
                                            point(x - px(4.), y - px(4.)),
                                            size(px(8.), px(8.)),
                                        ),
                                        rgb(MINT),
                                    )
                                    .corner_radii(px(4.)),
                                );
                            },
                        )
                        .size_full(),
                    ),
            )
    }
    fn top(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        row()
            .id("toolbar")
            .flex_wrap()
            .py(dp(10.))
            .bg(rgb(PANEL))
            .px(dp(18.))
            .min_h(dp(52.))
            .flex_none()
            .child(div().text_color(rgb(MINT)).text_size(dp(23.)).child("◈"))
            .when(!compact, |row| {
                row.child(
                    div()
                        .text_size(dp(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .mr(dp(18.))
                        .child("Image Alchemy"),
                )
            })
            .child(
                button(cx, "Open…", false, |s, _, cx| {
                    s.help = false;
                    s.open(cx)
                })
                .tooltip(tip("Open photos or a project in a new tab · Ctrl O")),
            )
            .child(
                button(cx, "Undo", false, |s, _, _| s.travel(-1))
                    .when(self.doc().past.is_empty(), |b| b.opacity(0.4)),
            )
            .child(
                button(cx, "Redo", false, |s, _, _| s.travel(1))
                    .when(self.doc().future.is_empty(), |b| b.opacity(0.4)),
            )
            .child(div().flex_1())
            .child(
                button(cx, "Help", self.help, |s, _, _| {
                    s.help = !s.help;
                    s.dimensions = None;
                    s.export_menu = false;
                })
                .tooltip(tip("Quick guide · F1")),
            )
            .when(!self.welcome() && !self.help, |r| {
                r.child(
                    button(cx, "Focus", self.focus_mode, |s, _, _| {
                        s.focus_mode = !s.focus_mode;
                        s.dimensions = None;
                    })
                    .tooltip(tip("Hide side panels · V")),
                )
                .child(
                    button(
                        cx,
                        if self.before { "Show edits" } else { "Before" },
                        self.before,
                        |s, _, _| s.compare(),
                    )
                    .tooltip(tip("Compare without filters and adjustments · B")),
                )
                .child(
                    button(cx, "Save project", false, |s, _, cx| s.save(true, cx))
                        .tooltip(tip("Keep original images and edits · Ctrl Shift S")),
                )
                .child(
                    button(cx, "Export…", true, |s, _, _| {
                        s.export_menu = !s.export_menu;
                        s.dimensions = None;
                    })
                    .tooltip(tip("Choose a format or quick export with Ctrl S")),
                )
            })
    }
    fn left(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let board = &self.state().board;
        let (w, h) = board.size;
        let mut side = column()
            .id("composition")
            .overflow_y_scroll()
            .flex_none()
            .w(dp(220.))
            .p(dp(15.))
            .rounded(dp(12.))
            .bg(rgb(PANEL))
            .child(heading("CANVAS"))
            .child(
                row()
                    .child(label(format!("{w} × {h} px")).flex_1())
                    .child(button(
                        cx,
                        "Resize",
                        self.dimensions.is_some(),
                        move |s, _, _| {
                            s.dimensions = if s.dimensions.is_some() {
                                None
                            } else {
                                s.replace_digits = true;
                                s.lock_ratio = true;
                                Some((0, [w.to_string(), h.to_string()]))
                            };
                        },
                    )),
            );
        if self.dimensions.is_some() {
            side = side.child(self.resize_ui(cx));
        }
        let mut layouts = row().flex_wrap();
        for layout in LAYOUTS {
            let active = board.layout == layout;
            let icon = layout_icon(layout, active);
            layouts = layouts.child(
                button(cx, "", active, move |s, _, _| s.layout(layout))
                    .tooltip(tip(format!(
                        "{layout:?} · {} photos",
                        layout.rects((60, 60), 0).len()
                    )))
                    .id(format!("layout-{layout:?}"))
                    .debug_selector(move || format!("layout-{layout:?}"))
                    .w(dp(42.))
                    .h(dp(36.))
                    .px_0()
                    .child(icon),
            );
        }
        side = side
            .child(heading("LAYOUT"))
            .child(layouts)
            .child(self.slider_control(12, cx));
        let mut colors = row();
        for (i, color) in [
            [0; 4],
            [255; 4],
            [24, 24, 28, 255],
            [246, 234, 211, 255],
            [154, 219, 204, 255],
            [227, 144, 118, 255],
        ]
        .into_iter()
        .enumerate()
        {
            let [r, g, b, _] = color;
            colors = colors.child(
                button(
                    cx,
                    if i == 0 { "∅" } else { "" },
                    false,
                    move |s, _, _| {
                        s.begin("Background");
                        s.doc_mut().state.board.background = color;
                    },
                )
                .id(("swatch", i))
                .tooltip(tip([
                    "Transparent",
                    "White",
                    "Charcoal",
                    "Cream",
                    "Mint",
                    "Coral",
                ][i]))
                .px_0()
                .size(dp(26.))
                .border_2()
                .border_color(rgb(if board.background == color {
                    MINT
                } else {
                    CONTROL
                }))
                .when(i != 0, |v| v.bg(rgb(u32::from_be_bytes([0, r, g, b])))),
            );
        }
        side = side
            .child(label("Background"))
            .child(colors)
            .child(heading("IMAGES"));
        let count = board.rects().len();
        for (i, slot) in board.slots[..count].iter().enumerate() {
            let text = if slot.source.is_some() {
                slot.name.as_str()
            } else {
                "Empty"
            };
            side = side.child(
                button(
                    cx,
                    format!(
                        "{:02}   {}",
                        i + 1,
                        text.chars().take(18).collect::<String>()
                    ),
                    i == self.state().selected,
                    move |s, _, _| s.doc_mut().state.selected = i,
                )
                .id(("slot", i))
                .justify_start()
                .overflow_hidden()
                .flex_none(),
            );
        }
        if board.slots[count..].iter().any(|s| s.source.is_some()) {
            side = side.child(label("Larger layouts reveal hidden images."));
        }
        if self.slot().source.is_none() {
            return side.child(button(cx, "Add photos…", true, |s, _, cx| {
                s.choose(true, cx)
            }));
        }
        if count > 1 {
            let selected = self.state().selected;
            let swap = |other: usize| {
                move |s: &mut Editor, _: &mut Window, _: &mut Context<Editor>| {
                    s.begin("Move photo");
                    let state = &mut s.doc_mut().state;
                    state.board.slots.swap(selected, other);
                    state.selected = other;
                }
            };
            side = side.child(
                row()
                    .child(
                        button(cx, "← Move", false, swap((selected + count - 1) % count))
                            .flex_1()
                            .tooltip(tip("Swap with previous cell")),
                    )
                    .child(
                        button(cx, "Move →", false, swap((selected + 1) % count))
                            .flex_1()
                            .tooltip(tip("Swap with next cell")),
                    ),
            );
        }
        side.child(
            row()
                .child(button(cx, "Replace", false, |s, _, cx| s.choose(true, cx)).flex_1())
                .child(button(cx, "Remove", false, |s, _, _| s.remove()).flex_1()),
        )
        .child(heading("TRANSFORM"))
        .child(
            row()
                .child(button(cx, "↶ 90°", false, |s, _, _| s.rotate(3)).flex_1())
                .child(button(cx, "↷ 90°", false, |s, _, _| s.rotate(1)).flex_1()),
        )
        .child(
            row()
                .child(
                    button(cx, "Mirror", self.slot().edit.mirror, |s, _, _| {
                        s.begin("Mirror");
                        let e = s.edit();
                        e.mirror = !e.mirror;
                        e.offset[0] *= -1.;
                    })
                    .flex_1(),
                )
                .child(
                    button(cx, "Flip", self.slot().edit.flip, |s, _, _| {
                        s.begin("Flip");
                        let e = s.edit();
                        e.flip = !e.flip;
                        e.offset[1] *= -1.;
                    })
                    .flex_1(),
                ),
        )
        .child(
            row()
                .child(
                    button(
                        cx,
                        "Fill",
                        !self.slot().edit.contain && !self.slot().edit.stretch,
                        |s, _, _| s.framing(false, false),
                    )
                    .flex_1()
                    .tooltip(tip("Crop to fill the cell")),
                )
                .child(
                    button(cx, "Fit photo", self.slot().edit.contain, |s, _, _| {
                        s.framing(true, false)
                    })
                    .flex_1()
                    .tooltip(tip("Show the entire photo without stretching")),
                )
                .child(
                    button(cx, "Stretch", self.slot().edit.stretch, |s, _, _| {
                        s.framing(false, true)
                    })
                    .flex_1()
                    .tooltip(tip("Resize to the cell, changing proportions")),
                ),
        )
        .child(self.slider_control(11, cx))
        .child(button(cx, "Center crop", false, |s, _, _| {
            s.begin("Center crop");
            s.edit().offset = [0.; 2];
        }))
    }
    fn framing(&mut self, contain: bool, stretch: bool) {
        self.begin(if contain {
            "Fit photo"
        } else if stretch {
            "Stretch"
        } else {
            "Fill cell"
        });
        let edit = self.edit();
        edit.contain = contain;
        edit.stretch = stretch;
        edit.offset = [0.; 2];
        edit.zoom = 0;
    }
    fn rotate(&mut self, n: u8) {
        self.begin("Rotate");
        let edit = self.edit();
        edit.turns = (edit.turns + n) % 4;
        std::mem::swap(&mut edit.mirror, &mut edit.flip);
        let [x, y] = edit.offset;
        edit.offset = if n == 1 { [-y, x] } else { [y, -x] };
        let board = &mut self.doc_mut().state.board;
        if board.layout == Layout::Single {
            board.size = (board.size.1, board.size.0);
            self.fit();
        }
    }
    fn right(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hist = self.preview.as_ref().map_or([0; 256], |p| p.histogram);
        let header = column()
            .id("inspector")
            .w(dp(272.))
            .flex_none()
            .p(dp(15.))
            .rounded(dp(12.))
            .bg(rgb(PANEL))
            .child(
                row()
                    .justify_between()
                    .child(heading("LUMINANCE"))
                    .child(label(format!("Slot {:02}", self.state().selected + 1))),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, window, _| {
                        window.paint_quad(fill(b, rgb(BASE)));
                        let max = hist.iter().max().copied().unwrap_or(0).max(1) as f32;
                        for (i, v) in hist.iter().enumerate() {
                            let height = b.size.height * (*v as f32 / max).sqrt();
                            let width = b.size.width / 256.;
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(b.origin.x + width * i as f32, b.bottom() - height),
                                    size(width + px(0.2), height),
                                ),
                                rgb(0x79c9ad),
                            ));
                        }
                    },
                )
                .w_full()
                .h(dp(76.))
                .flex_none(),
            )
            .child(
                row()
                    .child(
                        button(cx, "Adjust", self.panel == Panel::Adjust, |s, _, _| {
                            s.panel = Panel::Adjust
                        })
                        .flex_1(),
                    )
                    .child(
                        button(cx, "Effects", self.panel == Panel::Effects, |s, _, _| {
                            s.panel = Panel::Effects
                        })
                        .flex_1(),
                    )
                    .child(
                        button(cx, "History", self.panel == Panel::History, |s, _, _| {
                            s.panel = Panel::History
                        })
                        .flex_1(),
                    ),
            );
        let mut side = column()
            .id(("section", self.panel as usize))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if self.slot().source.is_none() && self.panel != Panel::History {
            return header
                .child(heading("EMPTY CELL"))
                .child(label(
                    "Add a photo here or select another image to start editing.",
                ))
                .child(button(cx, "Add a photo…", true, |s, _, cx| {
                    s.choose(true, cx)
                }));
        }
        match self.panel {
            Panel::Adjust => {
                let auto = self.gallery().map(|g| g.tone);
                side = side.child(
                    row()
                        .child(
                            button(cx, "Auto tone", false, move |s, _, _| {
                                if let Some(tone) = auto {
                                    s.begin("Auto tone");
                                    s.edit().tone = tone;
                                }
                            })
                            .flex_1()
                            .when(auto.is_none(), |b| b.opacity(0.4))
                            .tooltip(tip(
                                "Balance light and contrast using this photo’s histogram",
                            )),
                        )
                        .child(
                            button(cx, "Reset tone", false, |s, _, _| {
                                s.begin("Reset tone");
                                s.edit().tone = [0; 9];
                            })
                            .flex_1(),
                        ),
                );
                for i in 0..11 {
                    if let Some(title) = match i {
                        0 => Some("LIGHT"),
                        5 => Some("COLOR"),
                        9 => Some("FINISH"),
                        _ => None,
                    } {
                        side = side.child(heading(title));
                    }
                    side = side.child(self.slider_control(i, cx));
                }
            }
            Panel::Effects => {
                for (row_index, pair) in EFFECTS.chunks(2).enumerate() {
                    if let Some(group) = match row_index {
                        0 => Some("COLOR & TONE"),
                        2 => Some("DETAIL & TEXTURE"),
                        6 => Some("STYLIZE"),
                        9 => Some("NOISE"),
                        _ => None,
                    } {
                        side = side.child(heading(group));
                    }
                    let mut line = row().flex_none();
                    for (j, &effect) in pair.iter().enumerate() {
                        let image = self.gallery().map(|g| g.tiles[row_index * 2 + j].clone());
                        let name = match effect {
                            Effect::Natural => "Original".into(),
                            Effect::NormalNoise => "Gaussian noise".into(),
                            Effect::SCurve => "S-curve".into(),
                            Effect::SaltPepper => "Salt & pepper".into(),
                            Effect::ExpNoise => "Exp. noise".into(),
                            Effect::LaplaceNoise => "Laplace noise".into(),
                            Effect::Gaussian => "Soft blur".into(),
                            _ => format!("{effect:?}"),
                        };
                        line = line.child(
                            button(cx, "", self.slot().edit.effect == effect, move |s, _, _| {
                                if s.slot().edit.effect != effect {
                                    s.begin(format!("{effect:?}"));
                                    s.edit().effect = effect;
                                }
                            })
                            .id(("effect", row_index * 2 + j))
                            .debug_selector(move || format!("{effect:?}"))
                            .flex_1()
                            .flex_col()
                            .gap(dp(4.))
                            .h(dp(102.))
                            .px(dp(4.))
                            .child(
                                div()
                                    .w(dp(106.))
                                    .h(dp(70.))
                                    .rounded(dp(5.))
                                    .bg(rgb(BASE))
                                    .when_some(image, |tile, img| tile.child(art(img))),
                            )
                            .child(name),
                        );
                    }
                    side = side.child(line);
                }
            }
            Panel::History => {
                let d = self.doc();
                side = side.child(heading("CLICK TO RESTORE"));
                for (index, state) in d
                    .future
                    .iter()
                    .chain([&d.state])
                    .chain(d.past.iter().rev())
                    .enumerate()
                {
                    let i = d.past.len() + d.future.len() - index;
                    let delta = i as isize - d.past.len() as isize;
                    side = side.child(
                        button(
                            cx,
                            format!("{i:02}   {}", state.label),
                            delta == 0,
                            move |s, _, _| s.travel(delta),
                        )
                        .justify_start()
                        .flex_none(),
                    );
                }
                return header.child(side);
            }
        }
        header.child(
            side.child(button(cx, "Reset look", false, |s, _, _| {
                s.begin("Reset look");
                let e = s.edit();
                e.tone = [0; 9];
                e.grain = 0;
                e.vignette = 0;
                e.effect = Effect::Natural;
            }))
            .when(
                self.state()
                    .board
                    .slots
                    .iter()
                    .filter(|v| v.source.is_some())
                    .count()
                    > 1,
                |side| {
                    side.child(button(cx, "Copy look to all images", false, |s, _, _| {
                        let e = s.slot().edit.clone();
                        s.begin("Copy look");
                        for slot in &mut s.doc_mut().state.board.slots {
                            if slot.source.is_some() {
                                slot.edit.tone = e.tone;
                                slot.edit.grain = e.grain;
                                slot.edit.vignette = e.vignette;
                                slot.edit.effect = e.effect;
                            }
                        }
                    }))
                },
            ),
        )
    }
}
impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let start = self.welcome();
        let editing = !self.help && !start;
        let panels = editing && !self.focus_mode;
        if !start {
            self.refresh_preview(cx);
        }
        self.update_gallery(cx);
        let compact = window.viewport_size().width < window.rem_size() * 55.;
        let mut tabs = row().id("tabs").overflow_x_scroll().flex_1();
        for (i, doc) in self.docs.iter().enumerate() {
            let marker = if doc.saved == doc.state.revision {
                ""
            } else {
                " •"
            };
            tabs = tabs.child(
                button(
                    cx,
                    format!("{}{marker}", doc.name),
                    i == self.active,
                    move |s, _, _| s.select_tab(i),
                )
                .id(("tab", i))
                .tooltip(tip(doc.name.clone()))
                .max_w(dp(195.))
                .overflow_hidden()
                .flex_none(),
            );
        }
        let center = column()
            .flex_1()
            .min_w_0()
            .child(
                row()
                    .child(tabs)
                    .child(button(cx, "+ New", false, |s, _, _| s.add_tab()))
                    .child(button(cx, "×", false, |s, w, cx| {
                        s.confirm_close(false, w, cx)
                    })),
            )
            .when(self.help, |c| c.child(self.guide(cx)))
            .when(start && !self.help, |c| {
                c.child(self.start(window.viewport_size().width < window.rem_size() * 40., cx))
            })
            .when(editing, |c| {
                c.child(gwa_canvas::viewport::element(self, cx)).child(
                    row()
                        .flex_wrap()
                        .justify_center()
                        .child(button(cx, "−", false, |s, _, _| s.zoom_by(0.8)))
                        .child(
                            label(format!("{:.0}%", self.viewport.camera.zoom_percent()))
                                .w(dp(48.))
                                .text_center(),
                        )
                        .child(button(cx, "+", false, |s, _, _| s.zoom_by(1.25)))
                        .child(button(cx, "Fit", false, |s, _, _| s.fit()))
                        .child(button(cx, "100%", false, |s, _, _| s.viewport.reset_zoom()))
                        .child(button(cx, "Grid", self.viewport.show_grid, |s, _, _| {
                            s.viewport.toggle_grid()
                        })),
                )
            });
        let status = if self.status.is_empty() && start {
            "Drop photos or a .alchemy project anywhere"
        } else if self.status.is_empty() && self.before {
            "Showing the unfiltered layout   ·   Press B to return to your edits"
        } else if self.status.is_empty() && self.slot().source.is_none() {
            "Click an empty cell to add a photo"
        } else if self.status.is_empty() {
            "Drag to reframe   ·   Middle drag to pan   ·   Ctrl + wheel to zoom"
        } else {
            &self.status
        };
        app_root(&self.focus, cx)
            .bg(rgb(BASE))
            .text_color(rgb(TEXT))
            .text_size(dp(12.))
            .line_height(relative(1.35))
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_key_down(cx.listener(Self::keys))
            .on_drop(cx.listener(|s, paths: &ExternalPaths, window, cx| {
                if s.busy {
                    return;
                }
                let mut replace = false;
                if !s.welcome()
                    && !s.help
                    && let Some(bounds) = s.viewport.bounds()
                {
                    let mouse = window.mouse_position();
                    if bounds.contains(&mouse)
                        && let Some(index) = s.hit(
                            s.viewport
                                .camera
                                .window_to_world(mouse, gwa_canvas::viewport_center(bounds)),
                        )
                        && s.state().board.slots[index].source.is_none()
                    {
                        s.doc_mut().state.selected = index;
                        replace = true;
                    }
                }
                s.load(paths.paths().to_vec(), replace, cx);
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.slider.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        s.set_slider(e.position.x);
                    } else {
                        s.slider = None;
                        s.dirty = true;
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.slider.take().is_some() {
                        s.dirty = true;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.slider.take().is_some() {
                        s.dirty = true;
                        cx.notify();
                    }
                }),
            )
            .child(self.top(compact, cx))
            .when(self.export_menu && editing, |r| {
                r.child(self.export_options(cx))
            })
            .when(compact && panels, |root| {
                let mut switches = row().px(dp(10.)).pt(dp(8.));
                for (name, panel) in [("Layout", Sidebar::Layout), ("Edit", Sidebar::Inspector)] {
                    let selected = self.compact_panel == Some(panel);
                    switches = switches.child(button(cx, name, selected, move |s, _, _| {
                        s.compact_panel = (!selected).then_some(panel);
                        s.dimensions = None;
                    }));
                }
                root.child(switches)
            })
            .child(
                row()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .p(dp(10.))
                    .gap(dp(12.))
                    .when(
                        panels && (!compact || self.compact_panel == Some(Sidebar::Layout)),
                        |row| row.child(self.left(cx)),
                    )
                    .child(center)
                    .when(
                        panels && (!compact || self.compact_panel == Some(Sidebar::Inspector)),
                        |row| row.child(self.right(cx)),
                    ),
            )
            .child(
                row()
                    .flex_none()
                    .h(dp(30.))
                    .px(dp(16.))
                    .bg(rgb(PANEL))
                    .child(label(status).flex_1().truncate())
                    .child(label(if editing {
                        self.readout().unwrap_or_default()
                    } else {
                        String::new()
                    }))
                    .child(
                        label(if self.busy {
                            "Working…"
                        } else if !editing {
                            "F1  Help"
                        } else if self.rendering {
                            "Rendering…"
                        } else if self.before {
                            "Before"
                        } else {
                            "RGBA"
                        })
                        .text_color(rgb(MINT)),
                    ),
            )
    }
}
