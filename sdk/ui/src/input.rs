use std::ops::Range;

use crate::dp;
use gpui::{
    Bounds, ClipboardItem, ContentMask, Context, CursorStyle, ElementInputHandler,
    EntityInputHandler, FocusHandle, KeyDownEvent, MouseButton, Pixels, Point, ShapedLine,
    SharedString, TextAlign, TextRun, UTF16Selection, Window, canvas, div, fill, point, prelude::*,
    px, rgb, size,
};
use gwa_core::theme;
use unicode_segmentation::UnicodeSegmentation;

struct Layout {
    line: ShapedLine,
    origin: Point<Pixels>,
    bounds: Bounds<Pixels>,
}

pub struct LineInput {
    id: &'static str,
    key_context: &'static str,
    placeholder: &'static str,
    focus: FocusHandle,
    text: String,
    dark: bool,
    anchor: usize,
    caret: usize,
    marked: Option<Range<usize>>,
    layout: Option<Layout>,
    scroll: Pixels,
}

impl LineInput {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn dark(mut self) -> Self {
        self.dark = true;
        self
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }
    pub fn new(
        id: &'static str,
        key_context: &'static str,
        placeholder: &'static str,
        initial: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let end = initial.len();
        Self {
            id,
            key_context,
            placeholder,
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            text: initial,
            dark: false,
            anchor: end,
            caret: end,
            marked: None,
            layout: None,
            scroll: px(0.),
        }
    }

    pub fn set_text(&mut self, text: String, window: &Window, cx: &mut Context<Self>) {
        self.text = text;
        self.anchor = self.text.len();
        self.caret = self.anchor;
        self.marked = None;
        self.scroll = px(0.);
        self.changed(window, cx);
    }

    pub fn composing(&self) -> bool {
        self.marked.is_some()
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    fn select(&mut self, anchor: usize, caret: usize, window: &Window, cx: &mut Context<Self>) {
        self.anchor = anchor;
        self.caret = caret;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.layout = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn edit_range(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|range| self.byte_range(range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection())
    }

    fn byte_range(&self, range: Range<usize>) -> Range<usize> {
        let start = from_utf16(&self.text, range.start);
        start..from_utf16(&self.text, range.end).max(start)
    }

    fn utf16_range(&self, range: Range<usize>) -> Range<usize> {
        self.text[..range.start].encode_utf16().count()
            ..self.text[..range.end].encode_utf16().count()
    }

    fn previous(&self) -> usize {
        self.text
            .grapheme_indices(true)
            .rev()
            .find(|&(index, _)| index < self.caret)
            .map_or(0, |(index, _)| index)
    }

    fn next(&self) -> usize {
        self.text
            .grapheme_indices(true)
            .find(|&(index, _)| index > self.caret)
            .map_or(self.text.len(), |(index, _)| index)
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        self.layout.as_ref().map_or(self.text.len(), |layout| {
            layout
                .line
                .closest_index_for_x(position.x - layout.origin.x)
                .min(self.text.len())
        })
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let modifiers = stroke.modifiers;
        let key = stroke.key.as_str();
        let shortcut = if cfg!(target_os = "macos") {
            modifiers.platform && !modifiers.control
        } else {
            modifiers.control && !modifiers.platform
        };

        if self.composing() || modifiers.alt {
            return;
        }
        if shortcut && !modifiers.shift {
            match key {
                "a" => self.select(0, self.text.len(), window, cx),
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        self.replace_text_in_range(None, &text, window, cx);
                    }
                }
                "c" | "x" => {
                    let selection = self.selection();
                    if !selection.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            self.text[selection].to_owned(),
                        ));
                        if key == "x" {
                            self.replace_text_in_range(None, "", window, cx);
                        }
                    }
                }
                _ => return,
            }
        } else if !modifiers.control && !modifiers.platform {
            let selection = self.selection();
            let selecting = modifiers.shift;
            let destination = match key {
                "left" if !selecting && !selection.is_empty() => selection.start,
                "right" if !selecting && !selection.is_empty() => selection.end,
                "left" => self.previous(),
                "right" => self.next(),
                "home" => 0,
                "end" => self.text.len(),
                "backspace" | "delete" => {
                    let replaced = if selection.is_empty() {
                        if key == "backspace" {
                            self.previous()..self.caret
                        } else {
                            self.caret..self.next()
                        }
                    } else {
                        selection
                    };
                    self.replace_text_in_range(Some(self.utf16_range(replaced)), "", window, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            };
            self.select(
                if selecting { self.anchor } else { destination },
                destination,
                window,
                cx,
            );
        } else {
            return;
        }
        cx.stop_propagation();
    }
}

fn from_utf16(text: &str, offset: usize) -> usize {
    let mut count = 0;
    for (index, character) in text.char_indices() {
        if count >= offset {
            return index;
        }
        count += character.len_utf16();
    }
    text.len()
}

impl EntityInputHandler for LineInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.byte_range(range);
        adjusted.replace(self.utf16_range(range.clone()));
        Some(self.text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16_range(self.selection()),
            reversed: self.caret < self.anchor,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.byte_range(range);
        self.select(range.start, range.end, window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|range| self.utf16_range(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        self.changed(window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.edit_range(range);
        let text = text.replace(['\r', '\n', '\t'], " ");
        self.caret = range.start + text.len();
        self.anchor = self.caret;
        self.text.replace_range(range, &text);
        self.marked = None;
        self.changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.edit_range(range);
        let start = range.start;
        let text = text.replace(['\r', '\n', '\t'], " ");
        self.text.replace_range(range, &text);
        let end = start + text.len();
        self.marked = (!text.is_empty()).then_some(start..end);
        let selection = selection.unwrap_or_else(|| {
            let end = text.encode_utf16().count();
            end..end
        });
        self.anchor = start + from_utf16(&text, selection.start);
        self.caret = start + from_utf16(&text, selection.end);
        self.changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let range = self.byte_range(range);
        let x = |index| {
            (layout.origin.x + layout.line.x_for_index(index)).clamp(bounds.left(), bounds.right())
        };
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let layout = self.layout.as_ref()?;
        layout
            .bounds
            .contains(&position)
            .then(|| self.text[..self.index_at(position)].encode_utf16().count())
    }
}

impl Render for LineInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        let focus = self.focus.clone();
        let dark = self.dark;
        let focused = focus.is_focused(window);
        let view = cx.entity();
        let empty = self.text.is_empty();
        let text: SharedString = if empty {
            self.placeholder.into()
        } else {
            self.text.clone().into()
        };
        let caret = self.caret;
        let selection = self.selection();
        let marked = self.marked.clone();
        let last_scroll = self.scroll;

        div()
            .id(id)
            .debug_selector(move || id.into())
            .key_context(self.key_context)
            .track_focus(&self.focus)
            .w_full()
            .min_w_0()
            .h(dp(38.))
            .px(dp(10.))
            .py(dp(7.))
            .border_1()
            .border_color(rgb(if focused {
                theme::ACCENT
            } else if dark {
                0x424c64
            } else {
                0xd5dce6
            }))
            .rounded(dp(7.))
            .text_size(dp(14.))
            .bg(rgb(if dark { 0x10131c } else { 0xffffff }))
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|input, event: &gpui::MouseDownEvent, window, cx| {
                    input.focus.focus(window, cx);
                    window.request_virtual_keyboard();
                    let index = input.index_at(event.position);
                    input.select(
                        if event.modifiers.shift {
                            input.anchor
                        } else {
                            index
                        },
                        index,
                        window,
                        cx,
                    );
                }),
            )
            .on_mouse_move(
                cx.listener(|input, event: &gpui::MouseMoveEvent, window, cx| {
                    if event.dragging() && input.focus.is_focused(window) {
                        let caret = input.index_at(event.position);
                        if input.caret != caret {
                            input.select(input.anchor, caret, window, cx);
                        }
                    }
                }),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, view.clone()),
                            cx,
                        );
                        let style = window.text_style();
                        let run = TextRun {
                            len: text.len(),
                            font: style.font(),
                            color: if empty {
                                rgb(if dark { 0x9aa8c2 } else { theme::MUTED }).into()
                            } else {
                                style.color
                            },
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let line = window.text_system().shape_line(
                            text.clone(),
                            style.font_size.to_pixels(window.rem_size()),
                            &[run],
                            None,
                        );
                        let line_height = window.line_height();
                        let caret_x = line.x_for_index(caret);
                        let width = (bounds.size.width - px(2.)).max(px(1.));
                        let scroll = if empty {
                            px(0.)
                        } else {
                            last_scroll
                                .max(caret_x - width)
                                .min(caret_x)
                                .min((line.width - width).max(px(0.)))
                        };
                        let origin = point(
                            bounds.left() - scroll,
                            bounds.top() + (bounds.size.height - line_height) / 2.,
                        );
                        let x = |index| origin.x + line.x_for_index(index);
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            if focused && !selection.is_empty() {
                                window.paint_quad(fill(
                                    Bounds::from_corners(
                                        point(x(selection.start), bounds.top()),
                                        point(x(selection.end), bounds.bottom()),
                                    ),
                                    rgb(if dark { 0x514688 } else { 0xe4ddff }),
                                ));
                            }
                            line.paint(origin, line_height, TextAlign::Left, None, window, cx)
                                .ok();
                            if let Some(range) = &marked {
                                window.paint_quad(fill(
                                    Bounds::from_corners(
                                        point(x(range.start), bounds.bottom() - px(2.)),
                                        point(x(range.end), bounds.bottom() - px(1.)),
                                    ),
                                    rgb(theme::ACCENT),
                                ));
                            }
                            if focused && selection.is_empty() {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(x(caret), bounds.top() + px(2.)),
                                        size(px(1.), (bounds.size.height - px(4.)).max(px(0.))),
                                    ),
                                    rgb(theme::ACCENT),
                                ));
                            }
                        });
                        view.update(cx, |input, _| {
                            input.layout = Some(Layout {
                                line,
                                origin,
                                bounds,
                            });
                            input.scroll = scroll;
                        });
                    },
                )
                .size_full(),
            )
    }
}
