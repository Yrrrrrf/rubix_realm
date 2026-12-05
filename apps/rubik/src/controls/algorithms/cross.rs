use gpui::{Context, Div, FontWeight, Toggled, div, prelude::*, rgb};
use gwa_core::theme;
use gwa_ui::dp;

use crate::{RubikApp, cube::Sticker, viewport::sticker_color};

use super::super::{card, hint, row};

pub(super) fn element(app: &RubikApp, cx: &mut Context<RubikApp>) -> Div {
    let active = app.controls.cross_color;
    card("Cross color")
        .child(hint("Choose a color for the first layer. Solve cross turns that center to D and aligns the four edges with their side centers."))
        .child(row().children(Sticker::ALL.map(|color| {
            let name = color.name();
            let selected = color == active;
            div().id(("cross-color", color as usize))
                .debug_selector(move || format!("cross-color-{}", name.to_ascii_lowercase()))
                .tab_index(0)
                .aria_label(format!("{name} cross"))
                .aria_toggled(if selected { Toggled::True } else { Toggled::False })
                .flex().items_center().gap(dp(6.)).px(dp(9.)).py(dp(6.)).rounded(dp(7.))
                .border_1().border_color(rgb(if selected { theme::ACCENT } else { 0xdce2eb }))
                .bg(rgb(if selected { 0xf3efff } else { 0xffffff }))
                .hover(|style| style.bg(rgb(0xebe4ff)))
                .focus_visible(|style| style.border_color(rgb(theme::TEXT)))
                .text_size(dp(13.)).font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.controls.cross_color = color;
                    app.controls.solution.clear_error();
                    cx.notify();
                }))
                .child(div().size(dp(12.)).flex_none().rounded(dp(3.)).border_1()
                    .border_color(rgb(0x758094)).bg(rgb(sticker_color(color))))
                .child(name)
        })))
}
