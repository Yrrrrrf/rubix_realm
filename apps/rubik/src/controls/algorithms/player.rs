use gpui::{Context, Div, FontWeight, Window, div, prelude::*};
use gwa_ui::{Button, dp};

use crate::{
    RubikApp,
    cube::{cfop::Case, practice::Practice},
};

use super::super::{algorithm, button, move_token, row};

pub(super) fn element(app: &RubikApp, case: &Case, cx: &mut Context<RubikApp>) -> Div {
    let library = &app.controls.library;
    let playing = app.playback.pending() > 0;
    let next = app
        .playback
        .case_progress(case.id)
        .map_or(0, |progress| progress.next);
    let notation = case.notation.split_ascii_whitespace();
    let complete = next == notation.clone().count();
    let retrying = app
        .practice
        .as_ref()
        .is_some_and(|practice| practice.matches(case.id, app.controls.cross_color));

    let slow_button = Button::new(
        "slow-case",
        "Slow",
        cx.listener(|app, _, _, cx| {
            app.controls.library.slow = !app.controls.library.slow;
            cx.notify();
        }),
    );
    let slow_button = if library.slow {
        slow_button.primary()
    } else {
        slow_button
    };

    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(dp(5.))
        .child(
            row()
                .child(
                    div()
                        .pr(dp(4.))
                        .text_size(dp(13.))
                        .font_weight(FontWeight::BOLD)
                        .child(case.name),
                )
                .children(
                    notation
                        .enumerate()
                        .map(|(index, turn)| move_token(turn, index, Some(next), "case-move")),
                ),
        )
        .child(
            row()
                .child(if retrying {
                    button("retry-case", "Retry", practice, cx)
                } else {
                    button("practice-case", "Practice case", practice, cx)
                })
                .child(button("step-case", "Step", step, cx).disabled(playing || complete))
                .child(slow_button)
                .child(
                    button(
                        "apply-case",
                        if !playing && next > 0 && !complete {
                            "Play rest"
                        } else {
                            "Apply"
                        },
                        apply,
                        cx,
                    )
                    .primary(),
                )
                .child(button("stop-case", "Stop", algorithm::stop, cx).disabled(!playing)),
        )
}

fn practice(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    let Some(case) = app.controls.library.selected() else {
        return;
    };
    let color = app.controls.cross_color;
    if app
        .practice
        .as_ref()
        .is_none_or(|practice| !practice.matches(case.id, color))
    {
        app.practice = Some(Practice::new(case.id, &case.turns(), color));
    }
    let setup = app.practice.as_ref().unwrap().setup();
    app.replace_cube(setup, cx);
}

fn apply(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    queue_case(app, false, cx);
}

fn step(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    if app.playback.pending() == 0 {
        queue_case(app, true, cx);
    }
}

fn queue_case(app: &mut RubikApp, step: bool, cx: &mut Context<RubikApp>) {
    let library = &app.controls.library;
    let Some(case) = library.selected() else {
        return;
    };
    let turns = case.turns();
    let slow = library.slow;
    let next = if app.playback.pending() == 0 {
        app.playback
            .case_progress(case.id)
            .map_or(0, |progress| progress.next)
    } else {
        0
    };
    let range = if step {
        next..(next + 1).min(turns.len())
    } else if next < turns.len() {
        next..turns.len()
    } else {
        0..turns.len()
    };
    app.queue_playback(cx, |playback, now| {
        playback.enqueue_case(case.id, turns, range, slow, now)
    });
}
