use gpui::{App, Context, Entity, FontWeight, IntoElement, Window, div, prelude::*, rgb};
use gwa_ui::LineInput;
use gwa_ui::dp;

use crate::{
    RubikApp,
    viewport::affine::{Affine, IDENTITY_ROWS},
};

use super::{button, card, error, hint, row};

pub(super) const KEY_CONTEXT: &str = "RubikMatrix";
const ROW_IDS: [&str; 3] = ["matrix-row-1", "matrix-row-2", "matrix-row-3"];

#[derive(Default)]
enum Status {
    #[default]
    Idle,
    Applied([String; 3]),
    Error(String),
}

pub(super) struct Matrix {
    fields: [Entity<LineInput>; 3],
    status: Status,
}

fn row_text(row: [f64; 4]) -> String {
    let [a, b, c, d] = row;
    format!("{a}    {b}    {c}    {d}")
}

impl Matrix {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            fields: std::array::from_fn(|index| {
                cx.new(|cx| {
                    LineInput::new(
                        ROW_IDS[index],
                        KEY_CONTEXT,
                        "Four numbers",
                        row_text(IDENTITY_ROWS[index]),
                        cx,
                    )
                })
            }),
            status: Status::Idle,
        }
    }
}

fn parse(text: &[String; 3]) -> Result<Affine, String> {
    let mut rows = IDENTITY_ROWS;
    for (index, row) in text.iter().enumerate() {
        let values: Vec<_> = row
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|value| !value.is_empty())
            .collect();
        let values: [&str; 4] = values
            .try_into()
            .map_err(|_| format!("Row {} needs four numbers.", index + 1))?;
        for (column, value) in values.into_iter().enumerate() {
            rows[index][column] = value.parse().map_err(|_| {
                format!("Row {}, column {} is not a number.", index + 1, column + 1)
            })?;
        }
    }
    Affine::new(rows).map_err(str::to_owned)
}

pub(crate) fn apply(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    let matrix = &mut app.controls.matrix;
    if matrix.fields.iter().any(|field| field.read(cx).composing()) {
        return;
    }
    let rows = std::array::from_fn(|index| matrix.fields[index].read(cx).text().to_owned());
    matrix.status = match parse(&rows) {
        Ok(affine) => {
            app.viewport.apply(affine);
            Status::Applied(rows)
        }
        Err(error) => Status::Error(error),
    };
    cx.notify();
}

fn reset(app: &mut RubikApp, window: &mut Window, cx: &mut Context<RubikApp>) {
    for (field, row) in app.controls.matrix.fields.iter().zip(IDENTITY_ROWS) {
        field.update(cx, |field, cx| field.set_text(row_text(row), window, cx));
    }
    app.controls.matrix.status = Status::Idle;
    app.viewport.reset();
    cx.notify();
}

pub(super) fn element(panel: &Matrix, cx: &mut Context<RubikApp>) -> impl IntoElement {
    let text = match &panel.status {
        Status::Idle => None,
        Status::Applied(rows)
            if panel
                .fields
                .iter()
                .zip(rows)
                .all(|(field, applied)| field.read(cx).text() == applied) =>
        {
            Some(
                div()
                    .debug_selector(|| "matrix-applied".into())
                    .text_size(dp(13.))
                    .text_color(rgb(0x25664c))
                    .child("Matrix applied")
                    .into_any_element(),
            )
        }
        Status::Applied(_) => Some(hint("Apply to update the view.").into_any_element()),
        Status::Error(message) => Some(error("matrix-error", message.clone()).into_any_element()),
    };
    card("Affine matrix")
        .child(hint(
            "Enter four values per row. The last column moves the cube along X, Y, and Z.",
        ))
        .children(panel.fields.iter().enumerate().map(|(index, field)| {
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .child(
                    div()
                        .w(dp(14.))
                        .flex_none()
                        .text_size(dp(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x536075))
                        .child((index + 1).to_string()),
                )
                .child(div().flex_1().min_w_0().child(field.clone()))
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .text_size(dp(13.))
                .text_color(rgb(0x536075))
                .child(div().w(dp(14.)).font_weight(FontWeight::BOLD).child("4"))
                .child(div().px(dp(10.)).child("0    0    0    1")),
        )
        .children(text)
        .child(
            row()
                .child(button("apply-matrix", "Apply", apply, cx).primary())
                .child(button("reset-view", "Reset view", reset, cx)),
        )
}
