mod algorithm;
mod algorithms;
mod input;
mod matrix;
pub(crate) mod shortcuts;
mod solution;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, SharedString, Window, div, prelude::*,
    rgb,
};
use gwa_ui::{Button, dp};

use crate::{
    RubikApp,
    cube::{Sticker, playback::Playback},
    viewport::Highlights,
};

pub(crate) use algorithm::play;
pub(crate) use matrix::apply as apply_matrix;
pub(crate) use solution::solve;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Panel {
    #[default]
    Controls,
    Algorithms,
    Solution,
}

pub(crate) struct Controls {
    algorithm: algorithm::Algorithm,
    matrix: matrix::Matrix,
    library: algorithms::Library,
    panel: Panel,
    solution: solution::Solution,
    cross_color: Sticker,
}

impl Controls {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            algorithm: algorithm::Algorithm::new(cx),
            matrix: matrix::Matrix::new(cx),
            library: algorithms::Library::default(),
            panel: Panel::Controls,
            solution: solution::Solution::default(),
            cross_color: Sticker::Yellow,
        }
    }

    pub(crate) fn browsing_algorithms(&self) -> bool {
        self.panel == Panel::Algorithms
    }

    pub(crate) fn guided_panel(&self) -> bool {
        self.panel != Panel::Controls
    }

    pub(crate) fn solve_error(&self) -> Option<&str> {
        self.solution.error()
    }

    pub(crate) fn highlights(&self, playback: &Playback) -> Option<Highlights> {
        match self.panel {
            Panel::Controls => None,
            Panel::Algorithms => Some(self.library.highlights(playback, self.cross_color)),
            Panel::Solution => self.solution.highlights(playback),
        }
    }
}

pub(crate) fn tabs(app: &RubikApp, cx: &mut Context<RubikApp>) -> impl IntoElement {
    row().children(
        [
            ("controls-tab", "Controls", Panel::Controls),
            ("algorithms-tab", "Algorithms", Panel::Algorithms),
            ("solution-tab", "Transcript", Panel::Solution),
        ]
        .into_iter()
        .filter(|&(_, _, panel)| panel != Panel::Solution || app.controls.solution.has_run())
        .map(|(id, name, panel)| {
            let button = Button::new(
                id,
                name,
                cx.listener(move |app, _, _, cx| {
                    app.controls.panel = panel;
                    app.controls.library.clear_hover();
                    app.controls.solution.clear_error();
                    cx.notify();
                }),
            );
            if app.controls.panel == panel {
                button.primary()
            } else {
                button
            }
        }),
    )
}

pub(crate) fn element(app: &RubikApp, pinned: bool, cx: &mut Context<RubikApp>) -> AnyElement {
    match app.controls.panel {
        Panel::Algorithms => return algorithms::element(app, pinned, cx).into_any_element(),
        Panel::Solution => return solution::element(app, pinned, cx).into_any_element(),
        Panel::Controls => {}
    }
    div()
        .id("controls")
        .debug_selector(|| "rubik-controls".into())
        .flex()
        .flex_col()
        .gap(dp(14.))
        .w_full()
        .min_w_0()
        .child(algorithm::element(&app.controls.algorithm, cx))
        .child(matrix::element(&app.controls.matrix, cx))
        .into_any_element()
}

pub(crate) fn live_moves(app: &RubikApp) -> Option<Div> {
    let playback = &app.playback;
    let already_visible = match app.controls.panel {
        Panel::Algorithms => app
            .controls
            .library
            .selected()
            .is_some_and(|case| playback.active_case_id() == Some(case.id)),
        Panel::Solution => app.controls.solution.playing(playback),
        Panel::Controls => false,
    };
    if already_visible {
        return None;
    }
    let (turns, current) = playback.live_moves()?;
    let start = current.saturating_sub(2);
    let end = (current + 5).min(turns.len());
    Some(
        row().children(turns[start..end].iter().enumerate().map(|(index, turn)| {
            move_token(turn.to_string(), start + index, Some(current), "live-move")
        })),
    )
}

fn move_token(
    label: impl Into<SharedString>,
    index: usize,
    current: Option<usize>,
    id: &'static str,
) -> Div {
    let label = label.into();
    let active = current == Some(index);
    div()
        .debug_selector(move || {
            format!("{id}-{index}-{}", if active { "current" } else { "other" })
        })
        .px(dp(4.))
        .rounded(dp(4.))
        .text_size(dp(13.))
        .text_color(rgb(if current.is_some_and(|current| index < current) {
            0x536075
        } else {
            0x1a2433
        }))
        .when(active, |token| {
            token.bg(rgb(0xffd16b)).font_weight(FontWeight::BOLD)
        })
        .child(label)
}

fn card(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(dp(9.))
        .p(dp(15.))
        .rounded(dp(12.))
        .border_1()
        .border_color(rgb(0xdce2eb))
        .bg(rgb(0xffffff))
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_size(dp(15.))
                .child(title),
        )
}

fn hint(text: &'static str) -> Div {
    div()
        .text_color(rgb(0x536075))
        .text_size(dp(12.))
        .child(text)
}

fn row() -> Div {
    div().flex().flex_wrap().gap(dp(6.)).items_center()
}

fn error(id: &'static str, message: String) -> impl IntoElement {
    div()
        .debug_selector(move || id.into())
        .text_color(rgb(0xa1273d))
        .text_size(dp(13.))
        .child(message)
}

fn button(
    id: &'static str,
    label: &'static str,
    handle: fn(&mut RubikApp, &mut Window, &mut Context<RubikApp>),
    cx: &mut Context<RubikApp>,
) -> Button {
    Button::new(
        id,
        label,
        cx.listener(move |app, _, window, cx| handle(app, window, cx)),
    )
}
