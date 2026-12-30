use gpui::{App, Context, Entity, IntoElement, Window, prelude::*};
use gwa_ui::LineInput;

use crate::{RubikApp, cube::notation};

use super::{button, card, error, hint, row};

pub(super) const KEY_CONTEXT: &str = "RubikAlgorithm";

pub(super) struct Algorithm {
    field: Entity<LineInput>,
    error: Option<String>,
}

impl Algorithm {
    pub(super) fn new(cx: &mut App) -> Self {
        let field = cx.new(|cx| {
            LineInput::new(
                "algorithm-input",
                KEY_CONTEXT,
                "e.g. R U R' U'",
                String::new(),
                cx,
            )
        });
        Self { field, error: None }
    }
}

pub(crate) fn play(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    let field = app.controls.algorithm.field.read(cx);
    if field.composing() {
        return;
    }
    match notation::parse(field.text()) {
        Ok(turns) if !turns.is_empty() => {
            app.controls.algorithm.error = None;
            app.enqueue(turns, cx);
        }
        Ok(_) => app.controls.algorithm.error = Some("Enter a move or sequence to play.".into()),
        Err(error) => app.controls.algorithm.error = Some(error),
    }
    cx.notify();
}

pub(super) fn stop(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    app.stop(cx);
}

fn reset(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    app.controls.algorithm.error = None;
    app.reset_cube(cx);
}

pub(super) fn element(panel: &Algorithm, cx: &mut Context<RubikApp>) -> impl IntoElement {
    card("Algorithm")
        .child(panel.field.clone())
        .child(hint(
            "Faces R L U D F B · Slices M E S · Rotations x y z · Wide turns Rw, Uw…",
        ))
        .child(hint(
            "Use ' for reverse and 2 for a half turn. Press Enter to play.",
        ))
        .children(
            panel
                .error
                .clone()
                .map(|message| error("algorithm-error", message)),
        )
        .child(
            row()
                .child(button("play", "Play", play, cx).primary())
                .child(button("stop", "Stop", stop, cx))
                .child(button("reset-cube", "Reset cube", reset, cx)),
        )
}
