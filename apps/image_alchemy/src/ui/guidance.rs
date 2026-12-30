use super::*;

struct Hint(String);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x353942))
            .text_color(rgb(TEXT))
            .text_size(dp(12.))
            .px(dp(10.))
            .py(dp(6.))
            .rounded(dp(6.))
            .child(self.0.clone())
    }
}
pub(super) fn tip(text: impl Into<String>) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| Hint(text.clone())).into()
}
pub(super) fn art(image: Arc<RenderImage>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            _ = w.paint_image(b, b, px(6.).into(), image.clone(), 0, false);
        },
    )
    .size_full()
}
fn title(text: &'static str) -> Div {
    div()
        .text_size(dp(22.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(text)
}
pub(super) fn layout_icon(layout: Layout, active: bool) -> Div {
    let mut icon = div().w(dp(28.)).h(dp(22.)).relative();
    for r in layout.rects((30, 24), 2) {
        icon = icon.child(
            div()
                .absolute()
                .left(dp(r.x as f32 - 1.))
                .top(dp(r.y as f32 - 1.))
                .w(dp(r.w as f32))
                .h(dp(r.h as f32))
                .rounded(dp(1.))
                .bg(rgb(if active { BASE } else { MUTED })),
        );
    }
    icon
}
impl Editor {
    pub(super) fn layout(&mut self, layout: Layout) {
        if layout == self.state().board.layout {
            return;
        }
        self.begin(format!("{layout:?} layout"));
        let st = &mut self.doc_mut().state;
        st.board.layout = layout;
        st.selected = st.selected.min(st.board.rects().len() - 1);
        self.fit();
    }
    pub(super) fn start(&self, narrow: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut templates = row().flex_wrap().justify_center().gap(dp(10.));
        for (name, layout) in [
            ("Pair", Layout::Columns),
            ("Feature", Layout::Right),
            ("Grid", Layout::Quad),
            ("Mosaic", Layout::Nine),
        ] {
            templates = templates.child(
                button(cx, "", false, move |s, _, _| s.layout(layout))
                    .id(("template", layout as usize))
                    .debug_selector(move || format!("start-{layout:?}"))
                    .gap(dp(10.))
                    .h(dp(54.))
                    .w(dp(130.))
                    .child(layout_icon(layout, false))
                    .child(name),
            );
        }
        let welcome=column().gap(dp(16.)).justify_center()
            .child(label("IMAGE ALCHEMY").text_color(rgb(MINT)).font_weight(gpui::FontWeight::BOLD))
            .child(title("Start with a photo"))
            .child(div().text_size(dp(14.)).text_color(rgb(MUTED)).child("Drop photos here or open a saved project. Select several photos to create a collage."))
            .child(row().flex_wrap()
                .child(button(cx,"Open files…",true,|s,_,cx|s.open(cx)).h(dp(36.)).px(dp(18.)))
                .child(button(cx,"Try a sample",false,|s,_,cx|s.sample(cx)).h(dp(36.)).px(dp(15.))));
        let hero = row()
            .when(narrow, |r| r.flex_col())
            .gap(dp(28.))
            .bg(rgb(PANEL))
            .rounded(dp(18.))
            .p(dp(24.))
            .child(
                div()
                    .w(dp(246.))
                    .h(dp(164.))
                    .flex_none()
                    .child(art(self.sample_art.clone())),
            )
            .child(welcome.flex_1().min_w_0());
        column()
            .id("welcome")
            .flex_1()
            .overflow_y_scroll()
            .items_center()
            .p(dp(14.))
            .child(div().flex_1())
            .child(
                column()
                    .w_full()
                    .max_w(dp(680.))
                    .gap(dp(20.))
                    .flex_none()
                    .child(hero)
                    .child(heading("START WITH A LAYOUT").text_center())
                    .child(templates),
            )
            .child(div().flex_1())
    }
    pub(super) fn guide(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut guide = column()
            .w_full()
            .max_w(dp(645.))
            .gap(dp(12.))
            .rounded(dp(14.))
            .bg(rgb(PANEL))
            .p(dp(22.))
            .child(
                row()
                    .justify_between()
                    .child(title("Quick guide"))
                    .child(button(cx, "Done", true, |s, _, _| s.help = false)),
            )
            .child(label(
                "Open starts a new tab. Use Replace to change the selected photo.",
            ))
            .child(label(
                "Choose a layout, then click any empty cell to add a photo.",
            ))
            .child(label(
                "Crop zoom changes the photo. Canvas zoom only changes your view.",
            ))
            .child(heading("SHORTCUTS"));
        for (keys, action) in [
            ("Ctrl O / Ctrl N", "Open files / new tab"),
            ("Ctrl Z / Ctrl Y", "Undo / redo"),
            ("Ctrl S", "Export the finished image"),
            ("Ctrl Shift S", "Save an editable project"),
            ("B", "Compare with the unfiltered layout"),
            ("F / 0", "Fit / actual size"),
            ("V", "Show or hide side panels"),
            ("Drag", "Reframe a cropped photo"),
            ("Middle drag", "Pan the canvas"),
            ("Ctrl + wheel", "Zoom around the pointer"),
            ("Click a value", "Reset that adjustment"),
            ("F1 / Esc", "Help / return to editing"),
        ] {
            guide = guide.child(
                row()
                    .child(div().w(dp(152.)).text_color(rgb(MINT)).child(keys))
                    .child(div().flex_1().child(action)),
            );
        }
        column()
            .id("guide")
            .flex_1()
            .overflow_y_scroll()
            .items_center()
            .p(dp(10.))
            .child(guide.flex_none())
    }
    pub(super) fn export_options(&self, cx: &mut Context<Self>) -> Div {
        let (w, h) = self.state().board.size;
        let mut formats = row()
            .flex_wrap()
            .justify_center()
            .child(label(format!("{w} × {h} px")));
        for name in ["PNG", "JPEG", "WebP", "TIFF", "BMP"] {
            formats = formats.child(button(cx, name, self.format == name, move |s, _, _| {
                s.format = name
            }));
        }
        let hint = match self.format {
            "JPEG" => "Smaller photo file. Transparent areas become white.",
            "PNG" => "Lossless with transparency. Good for graphics and collages.",
            "WebP" => "Lossless web image with transparency.",
            "TIFF" => "Lossless image for print and further editing.",
            _ => "Uncompressed bitmap for older software.",
        };
        column()
            .bg(rgb(PANEL))
            .pb(dp(10.))
            .items_center()
            .child(formats)
            .child(
                row()
                    .flex_wrap()
                    .child(label(hint))
                    .child(button(cx, "Cancel", false, |s, _, _| s.export_menu = false))
                    .child(button(cx, "Choose location…", true, |s, _, cx| {
                        s.save(false, cx)
                    })),
            )
    }
    pub(super) fn resize_ui(&self, cx: &mut Context<Self>) -> Div {
        let (i, dims) = self.dimensions.as_ref().unwrap();
        let mut fields = row();
        for j in 0..2 {
            fields = fields.child(
                button(
                    cx,
                    format!("{} {}", ["W", "H"][j], dims[j]),
                    j == *i,
                    move |s, _, _| {
                        if let Some((index, _)) = &mut s.dimensions {
                            *index = j;
                            s.replace_digits = true;
                        }
                    },
                )
                .id(("dimension", j))
                .flex_1(),
            );
        }
        let mut sizes = row().flex_wrap();
        for (label, w, h) in [
            ("Square", 1080, 1080),
            ("Portrait", 1080, 1350),
            ("Story", 1080, 1920),
            ("HD", 1920, 1080),
        ] {
            sizes = sizes.child(
                button(cx, label, false, move |s, _, _| {
                    s.dimensions = Some((0, [w.to_string(), h.to_string()]));
                    s.replace_digits = true;
                    s.lock_ratio = false;
                })
                .w(dp(90.)),
            );
        }
        column()
            .child(label("Type width or height in pixels"))
            .child(fields)
            .child(button(
                cx,
                "Keep proportions",
                self.lock_ratio,
                |s, _, _| {
                    s.lock_ratio = !s.lock_ratio;
                    s.sync_ratio();
                },
            ))
            .child(sizes)
            .child(
                row()
                    .child(
                        button(cx, "Cancel", false, |s, _, _| s.dimensions = None)
                            .id("cancel-size")
                            .flex_1(),
                    )
                    .child(button(cx, "Apply size", true, |s, _, _| s.resize()).flex_1()),
            )
    }
    pub(super) fn sync_ratio(&mut self) {
        let (w, h) = self.state().board.size;
        if self.lock_ratio
            && let Some((i, dims)) = &mut self.dimensions
        {
            let (a, b) = if *i == 0 { (w, h) } else { (h, w) };
            dims[1 - *i] = dims[*i]
                .parse::<u32>()
                .map(|v| ((v as f64 * b as f64 / a as f64).round() as u32).to_string())
                .unwrap_or_default();
        }
    }
}
