mod cross;
mod player;

use gpui::{Context, Div, FontWeight, IntoElement, Stateful, Toggled, div, prelude::*, rgb};
use gwa_core::theme;
use gwa_ui::{Button, dp};

use crate::{
    RubikApp,
    cube::{
        Sticker,
        cfop::{self, Case, Stage},
        playback::Playback,
    },
    viewport::Highlights,
};

use super::{card, error, hint, row, solution};

#[derive(Default)]
pub(super) struct Library {
    stage: Stage,
    selected: usize,
    hovered: Option<usize>,
    slow: bool,
}

impl Library {
    pub(super) fn clear_hover(&mut self) {
        self.hovered = None;
    }

    pub(super) fn selected(&self) -> Option<&'static Case> {
        self.stage.cases().get(self.selected)
    }

    pub(super) fn highlights(&self, playback: &Playback, cross_color: Sticker) -> Highlights {
        let Some(case) = self.selected() else {
            return Highlights {
                affected: cfop::cross_highlights(&playback.cube, cross_color),
                turn: None,
            };
        };
        if let Some(hovered) = self
            .hovered
            .filter(|&index| index != self.selected)
            .and_then(|index| self.stage.cases().get(index))
        {
            return Highlights {
                affected: playback.cube.changed_cubies(&hovered.turns()),
                turn: None,
            };
        }
        let turns = case.turns();
        playback.case_progress(case.id).map_or_else(
            || Highlights {
                affected: playback.cube.changed_cubies(&turns),
                turn: turns.first().copied(),
            },
            |progress| Highlights {
                affected: progress.affected,
                turn: turns.get(progress.next).copied(),
            },
        )
    }
}

pub(super) fn element(
    app: &RubikApp,
    pinned: bool,
    cx: &mut Context<RubikApp>,
) -> impl IntoElement {
    let library = &app.controls.library;
    let stage = library.stage;
    let selected = library.selected;
    let tabs = row().children(Stage::ORDER.map(|tab| {
        let (id, name) = tab.tab();
        let button = Button::new(
            id,
            name,
            cx.listener(move |app, _, _, cx| {
                let library = &mut app.controls.library;
                if library.stage != tab {
                    library.stage = tab;
                    library.selected = 0;
                    library.clear_hover();
                    app.controls.solution.clear_error();
                    cx.notify();
                }
            }),
        );
        if tab == stage {
            button.primary()
        } else {
            button
        }
    }));

    div()
        .flex()
        .flex_col()
        .gap(dp(8.))
        .when(pinned, |panel| panel.size_full().min_h_0())
        .child(
            row()
                .flex_none()
                .justify_between()
                .child(tabs)
                .child(solution::stage_button(stage, app, cx)),
        )
        .children(
            app.controls
                .solution
                .error()
                .map(|message| error("solve-stage-error", message.to_owned())),
        )
        .child(
            div()
                .id(("cfop-cases", stage as usize))
                .debug_selector(|| "cfop-cases".into())
                .when(pinned, |cases| cases.flex_1().min_h_0().overflow_y_scroll())
                .child(if stage == Stage::Cross {
                    cross::element(app, cx).into_any_element()
                } else {
                    card(stage.title())
                        .child(hint(stage.description()))
                        .children(stage.cases().iter().enumerate().map(|(index, case)| {
                            case_row(case, stage, index, index == selected, cx)
                        }))
                        .into_any_element()
                }),
        )
        .children(
            library
                .selected()
                .map(|case| player::element(app, case, cx)),
        )
}

fn case_row(
    case: &Case,
    stage: Stage,
    index: usize,
    selected: bool,
    cx: &mut Context<RubikApp>,
) -> Stateful<Div> {
    let id = case.id;
    div()
        .id(id)
        .debug_selector(move || id.into())
        .tab_index(0)
        .aria_label(case.name)
        .aria_description(format!("{} {}", case.notation, case.description))
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .flex_col()
        .gap(dp(4.))
        .p(dp(10.))
        .rounded(dp(8.))
        .border_1()
        .border_color(rgb(if selected { theme::ACCENT } else { 0xdce2eb }))
        .bg(rgb(if selected { 0xf3efff } else { 0xffffff }))
        .hover(|style| style.bg(rgb(0xebe4ff)))
        .focus_visible(|style| style.border_color(rgb(theme::TEXT)))
        .cursor_pointer()
        .on_click(cx.listener(move |app, _, _, cx| {
            app.controls.library.selected = index;
            cx.notify();
        }))
        .on_hover(cx.listener(move |app, hovered, _, cx| {
            if !app.controls.browsing_algorithms() || app.controls.library.stage != stage {
                return;
            }
            let library = &mut app.controls.library;
            if *hovered {
                library.hovered = Some(index);
            } else if library.hovered == Some(index) {
                library.clear_hover();
            } else {
                return;
            }
            cx.notify();
        }))
        .child(
            div()
                .text_size(dp(13.))
                .font_weight(FontWeight::BOLD)
                .child(case.name),
        )
        .child(
            div()
                .text_size(dp(13.))
                .text_color(rgb(0x412a8c))
                .font_weight(FontWeight::SEMIBOLD)
                .child(case.notation),
        )
        .child(hint(case.description))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Modifiers, MouseMoveEvent, TestAppContext, px, size};

    use crate::{bind_keys, cube::Cube};

    use super::*;

    #[gpui::test]
    fn preview_follows_the_selected_cubies_through_playback(cx: &mut TestAppContext) {
        cx.update(bind_keys);
        let (app, window) = cx.add_window_view(RubikApp::new);
        window.simulate_resize(size(px(1180.), px(780.)));
        window.run_until_parked();

        let open = window.debug_bounds("algorithms-tab").unwrap().center();
        window.simulate_click(open, Modifiers::default());
        window.run_until_parked();
        let f2l = window.debug_bounds("cfop-f2l").unwrap().center();
        window.simulate_click(f2l, Modifiers::default());
        window.run_until_parked();

        let case = &Stage::F2l.cases()[1];
        let default_case = &Stage::F2l.cases()[0];
        let over_case = window.debug_bounds(case.id).unwrap().center();
        let viewport = window.debug_bounds("viewport").unwrap().center();
        for (position, hovered) in [(over_case, true), (viewport, false)] {
            window.simulate_event(MouseMoveEvent {
                position,
                modifiers: Modifiers::default(),
                pressed_button: None,
            });
            window.run_until_parked();
            window.update(|_, cx| {
                let app = app.read(cx);
                let solved = Cube::default();
                assert_eq!(app.playback.pending(), 0);
                assert_eq!(app.playback.cube, solved);
                let shown = if hovered { case } else { default_case };
                assert_eq!(
                    app.highlights(None).unwrap().affected,
                    solved.changed_cubies(&shown.turns())
                );
            });
        }

        window.simulate_click(over_case, Modifiers::default());
        window.run_until_parked();
        let affected = Cube::default().changed_cubies(&case.turns());
        window.simulate_event(MouseMoveEvent {
            position: viewport,
            modifiers: Modifiers::default(),
            pressed_button: None,
        });
        window.run_until_parked();
        window.update(|_, cx| {
            let highlights = app.read(cx).highlights(None).unwrap();
            assert_eq!(highlights.affected, affected);
            assert_eq!(highlights.turn, case.turns().first().copied());
        });
        let apply = window.debug_bounds("apply-case").unwrap().center();
        window.simulate_click(apply, Modifiers::default());
        window.run_until_parked();
        window.update(|_, cx| {
            assert_eq!(app.read(cx).playback.pending(), case.turns().len());
        });

        window.executor().advance_clock(Duration::from_millis(270));
        window.run_until_parked();
        window.update(|_, cx| {
            let app = app.read(cx);
            let animation = app.playback.animation(cx.background_executor().now());
            let highlights = app.highlights(animation).unwrap();
            assert_eq!(highlights.affected, affected);
            assert_eq!(highlights.turn, Some(case.turns()[1]));
            assert_ne!(app.playback.cube, Cube::default());
        });

        window.executor().advance_clock(Duration::from_secs(3));
        window.run_until_parked();
        let mut expected = Cube::default();
        for turn in case.turns() {
            expected.apply(turn);
        }
        window.update(|_, cx| assert_eq!(app.read(cx).playback.cube, expected));
    }
}
