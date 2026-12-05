use gpui::{Context, Div, FontWeight, IntoElement, Window, div, prelude::*, rgb};
use gwa_ui::{Button, dp};

use crate::{
    RubikApp,
    cube::{
        Cube, Turn,
        cfop::{self, Algorithm, Plan, PlanError, Stage, StagePlan},
        playback::Playback,
    },
    viewport::Highlights,
};

use super::{Panel, button, card, hint, move_token, row};

#[derive(Default)]
pub(super) struct Solution {
    generation: u64,
    run: Option<Run>,
    error: Option<String>,
    slow: bool,
}

struct Run {
    id: u64,
    initial: Cube,
    plan: Plan,
    turns: Vec<Turn>,
    ends: Vec<usize>,
}

impl Run {
    fn new(id: u64, initial: Cube, plan: Plan) -> Self {
        let mut turns = Vec::new();
        let mut ends = Vec::new();
        for algorithm in plan.stages.iter().flat_map(|stage| &stage.algorithms) {
            turns.extend_from_slice(&algorithm.turns);
            ends.push(turns.len());
        }
        Self {
            id,
            initial,
            plan,
            turns,
            ends,
        }
    }

    fn next(&self, playback: &Playback) -> Option<usize> {
        playback
            .solution_progress(self.id)
            .map(|progress| progress.next)
            .or_else(|| (playback.cube == self.initial).then_some(0))
    }

    fn current(&self, next: usize) -> Option<(Stage, &Algorithm, usize)> {
        let mut offset = 0;
        for stage in &self.plan.stages {
            for algorithm in &stage.algorithms {
                let end = offset + algorithm.turns.len();
                if next < end {
                    return Some((stage.stage, algorithm, offset));
                }
                offset = end;
            }
        }
        None
    }
}

impl Solution {
    pub(super) fn has_run(&self) -> bool {
        self.run.is_some()
    }

    pub(super) fn playing(&self, playback: &Playback) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| playback.playing_solution(run.id))
    }

    pub(super) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(super) fn clear_error(&mut self) {
        self.error = None;
    }

    pub(super) fn highlights(&self, playback: &Playback) -> Option<Highlights> {
        let run = self.run.as_ref()?;
        let next = run.next(playback)?;
        let (_, algorithm, start) = run.current(next)?;
        let affected = playback.solution_progress(run.id).map_or_else(
            || playback.cube.changed_cubies(&algorithm.turns),
            |progress| progress.affected,
        );
        Some(Highlights {
            affected,
            turn: algorithm.turns.get(next - start).copied(),
        })
    }
}

pub(crate) fn solve(app: &mut RubikApp, cx: &mut Context<RubikApp>) {
    start(app, None, cx);
}

pub(super) fn stage_button(stage: Stage, app: &RubikApp, cx: &mut Context<RubikApp>) -> Button {
    let (id, title) = match stage {
        Stage::Cross => ("solve-cross", "Solve cross"),
        Stage::F2l => ("solve-f2l", "Solve F2L"),
        Stage::Oll => ("solve-oll", "Solve OLL"),
        Stage::Pll => ("solve-pll", "Solve PLL"),
    };
    Button::new(
        id,
        title,
        cx.listener(move |app, _, _, cx| start(app, Some(stage), cx)),
    )
    .disabled(app.playback.pending() > 0)
}

fn start(app: &mut RubikApp, only: Option<Stage>, cx: &mut Context<RubikApp>) {
    if app.playback.pending() > 0 {
        return;
    }
    let cube = app.playback.cube.clone();
    let color = app.controls.cross_color;
    let solution = &mut app.controls.solution;
    match cfop::plan(&cube, only, color) {
        Ok(plan) => {
            solution.generation += 1;
            solution.run = Some(Run::new(solution.generation, cube, plan));
            solution.clear_error();
            app.controls.panel = Panel::Solution;
            queue(app, false, cx);
        }
        Err(error) => {
            solution.error = Some(match error {
                PlanError::Prerequisite(Stage::Cross) => {
                    format!("Complete the {} cross first.", color.name().to_lowercase())
                }
                PlanError::Prerequisite(stage) => format!("Complete {} first.", stage.tab().1),
                PlanError::NoRoute(stage) => {
                    format!("Could not plan {} from this cube.", stage.tab().1)
                }
            });
            cx.notify();
        }
    }
}

pub(super) fn element(
    app: &RubikApp,
    pinned: bool,
    cx: &mut Context<RubikApp>,
) -> impl IntoElement {
    let solution = &app.controls.solution;
    let run = solution
        .run
        .as_ref()
        .expect("a transcript has a solution plan");
    let cross_color = run.plan.cross_color;
    let next = run.next(&app.playback);
    let current = next.and_then(|next| run.current(next));
    let playing = app.playback.pending() > 0;
    let can_play = !playing && current.is_some();
    let slow = Button::new(
        "solution-slow",
        "Slow",
        cx.listener(|app, _, _, cx| {
            app.controls.solution.slow = !app.controls.solution.slow;
            cx.notify();
        }),
    )
    .disabled(playing);
    let slow = if solution.slow { slow.primary() } else { slow };
    let mut offset = 0;

    div()
        .flex()
        .flex_col()
        .gap(dp(8.))
        .when(pinned, |panel| panel.size_full().min_h_0())
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(dp(4.))
                .child(
                    div()
                        .text_size(dp(15.))
                        .font_weight(FontWeight::BOLD)
                        .debug_selector(move || {
                            format!("solution-cross-{}", cross_color.name().to_ascii_lowercase())
                        })
                        .child(format!("CFOP transcript · {} cross", cross_color.name())),
                )
                .map(|header| {
                    if let (Some(next), Some((stage, algorithm, offset))) = (next, current) {
                        let within = next - offset;
                        let from = within.saturating_sub(2);
                        let to = (within + 5).min(algorithm.turns.len());
                        header
                            .child(hint_text(format!(
                                "{} · {} · Move {} of {}",
                                stage.tab().1,
                                algorithm.name,
                                next + 1,
                                run.turns.len()
                            )))
                            .child(row().children((from..to).map(|index| {
                                move_token(
                                    algorithm.turns[index].to_string(),
                                    offset + index,
                                    Some(next),
                                    "solution-live",
                                )
                            })))
                    } else if next.is_some() {
                        header.child(
                            div()
                                .debug_selector(|| "solution-complete".into())
                                .child(hint("Plan complete.")),
                        )
                    } else {
                        header.child(hint(
                            "Cube changed. Choose Solve to plan from its current state.",
                        ))
                    }
                }),
        )
        .child(
            div()
                .id(("solution-timeline", run.id as usize))
                .debug_selector(|| "solution-timeline".into())
                .when(pinned, |panel| panel.flex_1().min_h_0().overflow_y_scroll())
                .child(
                    div().flex().flex_col().gap(dp(8.)).children(
                        run.plan
                            .stages
                            .iter()
                            .map(|stage| stage_card(stage, &mut offset, next)),
                    ),
                ),
        )
        .child(
            row()
                .flex_none()
                .child(
                    button("solution-play", "Play", play, cx)
                        .primary()
                        .disabled(!can_play),
                )
                .child(
                    button("solution-pause", "Pause", pause, cx)
                        .disabled(!solution.playing(&app.playback)),
                )
                .child(button("solution-step", "Step", step, cx).disabled(!can_play))
                .child(slow),
        )
}

fn stage_card(stage: &StagePlan, offset: &mut usize, next: Option<usize>) -> Div {
    let name = stage.stage.tab().1;
    card(name)
        .debug_selector(move || format!("solution-stage-{name}"))
        .when(stage.algorithms.is_empty(), |card| {
            card.child(hint("Already complete."))
        })
        .children(stage.algorithms.iter().map(|algorithm| {
            let start = *offset;
            *offset += algorithm.turns.len();
            let end = algorithm.turns.len() - algorithm.alignment;
            div()
                .flex()
                .flex_col()
                .gap(dp(4.))
                .border_t_1()
                .border_color(rgb(0xdce2eb))
                .pt(dp(8.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(dp(13.))
                        .child(algorithm.name.clone()),
                )
                .children(
                    [
                        ("Setup", 0..algorithm.setup),
                        ("", algorithm.setup..end),
                        ("Align", end..algorithm.turns.len()),
                    ]
                    .into_iter()
                    .filter(|(_, range)| !range.is_empty())
                    .map(|(label, range)| {
                        row()
                            .when(!label.is_empty(), |row| row.child(hint(label)))
                            .children(range.map(|index| {
                                move_token(
                                    algorithm.turns[index].to_string(),
                                    start + index,
                                    next,
                                    "solution-move",
                                )
                            }))
                    }),
                )
        }))
}

fn hint_text(text: String) -> Div {
    div()
        .text_size(dp(12.))
        .text_color(rgb(0x536075))
        .child(text)
}

fn play(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    queue(app, false, cx);
}

fn pause(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    app.stop(cx);
}

fn step(app: &mut RubikApp, _: &mut Window, cx: &mut Context<RubikApp>) {
    queue(app, true, cx);
}

fn queue(app: &mut RubikApp, step: bool, cx: &mut Context<RubikApp>) {
    if app.playback.pending() > 0 {
        return;
    }
    let solution = &app.controls.solution;
    let Some(run) = &solution.run else { return };
    let Some(next) = run.next(&app.playback) else {
        return;
    };
    let end = if step {
        (next + 1).min(run.turns.len())
    } else {
        run.turns.len()
    };
    let (id, turns, ends, slow) = (run.id, run.turns.clone(), run.ends.clone(), solution.slow);
    app.queue_playback(cx, |playback, now| {
        playback.enqueue_solution(id, turns, ends, next..end, slow, now)
    });
}
