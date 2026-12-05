use std::time::Duration;

use gpui::{
    ClipboardItem, Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase,
    VisualTestContext, point, px, size,
};
use gwa_rubik::{RubikApp, bind_keys};

fn app(cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(bind_keys);
    let (_, window) = cx.add_window_view(RubikApp::new);
    window.simulate_resize(size(px(1180.), px(780.)));
    window.run_until_parked();
    window
}

fn click(window: &mut VisualTestContext, id: &'static str) {
    let center = window.debug_bounds(id).expect(id).center();
    window.simulate_click(center, Modifiers::default());
    window.run_until_parked();
}

fn key(window: &mut VisualTestContext, keys: &str) {
    window.simulate_keystrokes(keys);
    window.run_until_parked();
}

fn modified(window: &mut VisualTestContext, shortcut: &str) {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    key(window, &format!("{modifier}-{shortcut}"));
}

fn replace(window: &mut VisualTestContext, id: &'static str, text: &str) {
    click(window, id);
    modified(window, "a");
    window.simulate_input(text);
    window.run_until_parked();
}

fn advance(window: &mut VisualTestContext, ms: u64) {
    window.executor().advance_clock(Duration::from_millis(ms));
    window.run_until_parked();
}

fn exists(window: &mut VisualTestContext, id: &'static str) -> bool {
    window.debug_bounds(id).is_some()
}

#[gpui::test]
fn notation_field_validates_the_whole_sequence_and_plays_in_order(cx: &mut TestAppContext) {
    let window = app(cx);
    replace(window, "algorithm-input", "R Q U");
    key(window, "enter");
    assert!(exists(window, "algorithm-error"));
    assert!(exists(window, "cube-0-Solved"));

    replace(window, "algorithm-input", "R U U′ R'");
    key(window, "enter");
    assert!(!exists(window, "algorithm-error"));
    assert!(exists(window, "cube-4-Solved"));
    advance(window, 260);
    assert!(exists(window, "cube-3-Mixed"));
    advance(window, 800);
    assert!(exists(window, "cube-0-Solved"));
}

#[gpui::test]
fn notation_field_accepts_clipboard_and_keyboard_edits(cx: &mut TestAppContext) {
    let window = app(cx);
    click(window, "algorithm-input");
    window.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("R\nU2Q".to_owned())));
    modified(window, "v");
    key(window, "backspace");
    key(window, "home shift-right");
    window.simulate_input("F");
    window.run_until_parked();
    click(window, "play");
    assert!(exists(window, "cube-2-Solved"));
    assert!(!exists(window, "algorithm-error"));
}

#[gpui::test]
fn viewport_move_keys_stop_and_reset_work_during_playback(cx: &mut TestAppContext) {
    let window = app(cx);
    click(window, "viewport");
    key(window, "r");
    advance(window, 260);
    assert!(exists(window, "cube-0-Mixed"));
    key(window, "shift-r");
    advance(window, 260);
    assert!(exists(window, "cube-0-Solved"));

    replace(window, "algorithm-input", "R U F");
    click(window, "play");
    advance(window, 260);
    click(window, "stop");
    advance(window, 2000);
    assert!(exists(window, "cube-0-Mixed"));
    click(window, "play");
    click(window, "reset-cube");
    advance(window, 2000);
    assert!(exists(window, "cube-0-Solved"));
}

#[gpui::test]
fn shuffle_replaces_the_cube_and_cancels_pending_moves_in_either_tab(cx: &mut TestAppContext) {
    let window = app(cx);
    replace(window, "algorithm-input", "R U U' R'");
    click(window, "play");
    assert!(exists(window, "cube-4-Solved"));
    click(window, "shuffle");
    assert!(exists(window, "cube-0-Mixed"));

    click(window, "algorithms-tab");
    click(window, "cfop-f2l");
    click(window, "apply-case");
    assert!(exists(window, "cube-3-Mixed"));
    click(window, "shuffle");
    advance(window, 2000);
    assert!(exists(window, "cube-0-Mixed"));
    assert!(exists(window, "f2l-right-insert"));

    click(window, "controls-tab");
    click(window, "reset-cube");
    assert!(exists(window, "cube-0-Solved"));
}

#[gpui::test]
fn practice_can_be_stepped_played_slowly_undone_and_retried(cx: &mut TestAppContext) {
    let window = app(cx);
    click(window, "algorithms-tab");
    click(window, "cfop-f2l");
    click(window, "practice-case");
    assert!(exists(window, "cube-0-Mixed"));
    assert!(exists(window, "case-move-0-current"));

    click(window, "slow-case");
    click(window, "step-case");
    advance(window, 260);
    assert!(exists(window, "cube-1-Mixed"));
    assert!(exists(window, "case-move-0-current"));
    advance(window, 260);
    assert!(exists(window, "cube-0-Mixed"));
    assert!(exists(window, "case-move-1-current"));

    click(window, "apply-case");
    assert!(exists(window, "cube-2-Mixed"));
    advance(window, 1100);
    assert!(exists(window, "cube-0-Solved"));
    click(window, "undo");
    assert!(exists(window, "cube-0-Mixed"));
    assert!(exists(window, "case-move-1-current"));

    click(window, "step-case");
    click(window, "retry-case");
    advance(window, 1500);
    assert!(exists(window, "cube-0-Mixed"));
    assert!(exists(window, "case-move-0-current"));
    click(window, "apply-case");
    advance(window, 1600);
    assert!(exists(window, "cube-0-Solved"));
    click(window, "undo");
    assert!(exists(window, "cube-0-Mixed"));
    assert!(exists(window, "case-move-0-current"));
}

#[gpui::test]
fn undo_reverts_keyboard_turns_individually(cx: &mut TestAppContext) {
    let window = app(cx);
    click(window, "viewport");
    key(window, "r u");
    advance(window, 600);
    click(window, "undo");
    assert!(exists(window, "cube-0-Mixed"));
    click(window, "undo");
    assert!(exists(window, "cube-0-Solved"));
}

#[gpui::test]
fn solve_plays_all_cfop_stages_with_a_live_transcript(cx: &mut TestAppContext) {
    let window = app(cx);
    replace(window, "algorithm-input", "R U2 F L2 D B' M E S' Rw y");
    click(window, "play");
    assert!(exists(window, "live-move-0-current"));
    advance(window, 4000);
    assert!(exists(window, "cube-0-Mixed"));

    click(window, "solve-cube");
    for stage in [
        "solution-stage-Cross",
        "solution-stage-F2L",
        "solution-stage-OLL",
        "solution-stage-PLL",
    ] {
        assert!(exists(window, stage));
    }
    assert!(exists(window, "solution-live-0-current"));
    window.simulate_resize(size(px(530.), px(550.)));
    window.run_until_parked();
    let timeline = window.debug_bounds("solution-timeline").unwrap();
    assert!(window.debug_bounds("viewport").unwrap().bottom() < timeline.top());
    assert!(timeline.size.height > px(55.));
    assert!(window.debug_bounds("solution-pause").unwrap().bottom() <= px(550.));
    click(window, "solution-pause");
    advance(window, 1000);
    assert!(exists(window, "cube-0-Mixed"));
    assert!(exists(window, "solution-live-0-current"));
    click(window, "solution-step");
    advance(window, 500);
    assert!(exists(window, "solution-live-1-current"));
    click(window, "solution-play");
    advance(window, 60_000);
    assert!(exists(window, "cube-0-Solved"));
    assert!(exists(window, "solution-complete"));
}

#[gpui::test]
fn stage_solve_checks_prerequisites_and_can_play_each_stage_alone(cx: &mut TestAppContext) {
    let window = app(cx);
    click(window, "viewport");
    key(window, "r");
    advance(window, 500);
    click(window, "algorithms-tab");
    click(window, "cfop-f2l");
    click(window, "solve-f2l");
    assert!(exists(window, "solve-stage-error"));
    assert!(exists(window, "cube-0-Mixed"));

    for (tab, solve, stage) in [
        ("cfop-f2l", "solve-f2l", "solution-stage-F2L"),
        ("cfop-oll", "solve-oll", "solution-stage-OLL"),
        ("cfop-pll", "solve-pll", "solution-stage-PLL"),
    ] {
        click(window, "algorithms-tab");
        click(window, tab);
        click(window, "practice-case");
        click(window, solve);
        assert!(exists(window, stage));
        assert!(!exists(window, "solution-stage-Cross"));
        assert!(exists(window, "solution-live-0-current"));
        advance(window, 15_000);
        assert!(exists(window, "solution-complete"));
    }
    assert!(exists(window, "cube-0-Solved"));
}

#[gpui::test]
fn cross_menu_selects_the_color_for_cross_and_f2l_solves(cx: &mut TestAppContext) {
    let window = app(cx);
    replace(window, "algorithm-input", "R U F D2 L' B");
    click(window, "play");
    advance(window, 2000);
    click(window, "algorithms-tab");
    let tabs = ["cfop-cross", "cfop-f2l", "cfop-oll", "cfop-pll"];
    for pair in tabs.windows(2) {
        assert!(
            window.debug_bounds(pair[0]).unwrap().left()
                < window.debug_bounds(pair[1]).unwrap().left()
        );
    }
    for color in [
        "cross-color-white",
        "cross-color-yellow",
        "cross-color-red",
        "cross-color-orange",
        "cross-color-green",
        "cross-color-blue",
    ] {
        assert!(exists(window, color));
    }

    click(window, "cross-color-green");
    click(window, "solve-cross");
    assert!(exists(window, "solution-cross-green"));
    assert!(exists(window, "solution-stage-Cross"));
    assert!(!exists(window, "solution-stage-F2L"));
    advance(window, 5000);
    assert!(exists(window, "solution-complete"));

    click(window, "algorithms-tab");
    click(window, "cfop-f2l");
    click(window, "solve-f2l");
    assert!(exists(window, "solution-cross-green"));
    assert!(exists(window, "solution-stage-F2L"));
    assert!(!exists(window, "solution-stage-Cross"));
    advance(window, 20_000);
    assert!(exists(window, "solution-complete"));
}

#[gpui::test]
fn matrix_apply_is_independent_of_puzzle_moves(cx: &mut TestAppContext) {
    let window = app(cx);
    click(window, "viewport");
    key(window, "f");
    advance(window, 260);
    assert!(exists(window, "cube-0-Mixed"));

    replace(window, "matrix-row-1", "1, .25, 0, .75");
    key(window, "enter");
    assert!(exists(window, "matrix-applied"));
    assert!(exists(window, "cube-0-Mixed"));

    replace(window, "matrix-row-2", "0 0 0 0");
    assert!(!exists(window, "matrix-applied"));
    click(window, "apply-matrix");
    assert!(exists(window, "matrix-error"));
    assert!(!exists(window, "matrix-applied"));
    click(window, "reset-view");
    assert!(!exists(window, "matrix-error"));
    assert!(exists(window, "cube-0-Mixed"));
    click(window, "apply-matrix");
    assert!(exists(window, "matrix-applied"));
}

#[gpui::test]
fn shared_zoom_still_works_inside_inputs_and_layout_stacks(cx: &mut TestAppContext) {
    let window = app(cx);
    let original = window.debug_bounds("algorithm-input").unwrap();
    let wide_view = window.debug_bounds("viewport").unwrap();
    assert!(original.left() >= wide_view.right());
    click(window, "algorithm-input");
    modified(window, "=");
    assert!(window.debug_bounds("algorithm-input").unwrap().size.height > original.size.height);
    modified(window, "0");
    assert_eq!(
        window.debug_bounds("algorithm-input").unwrap().size.height,
        original.size.height
    );

    window.simulate_resize(size(px(530.), px(780.)));
    window.run_until_parked();
    let narrow_view = window.debug_bounds("viewport").unwrap();
    let field = window.debug_bounds("algorithm-input").unwrap();
    assert!(field.top() > narrow_view.bottom());
    assert!(field.left() >= px(0.) && field.right() <= px(530.));
}

#[gpui::test]
fn full_zoom_keeps_matrix_controls_reachable_by_scrolling(cx: &mut TestAppContext) {
    let window = app(cx);
    click(window, "algorithm-input");
    for _ in 0..12 {
        modified(window, "+");
    }
    assert_eq!(
        window.debug_bounds("algorithm-input").unwrap().size.height,
        px(76.)
    );
    assert!(window.debug_bounds("apply-matrix").unwrap().bottom() > px(780.));
    window.simulate_event(ScrollEvent {
        position: point(px(500.), px(500.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-3000.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    window.run_until_parked();
    assert!(window.debug_bounds("apply-matrix").unwrap().bottom() <= px(780.));
    click(window, "apply-matrix");
    assert!(exists(window, "matrix-applied"));
}

#[gpui::test]
fn all_cfop_stages_are_reachable_and_the_narrow_preview_stays_visible(cx: &mut TestAppContext) {
    let window = app(cx);
    window.simulate_resize(size(px(530.), px(550.)));
    window.run_until_parked();
    click(window, "algorithms-tab");
    click(window, "cfop-f2l");
    assert!(exists(window, "f2l-right-insert"));
    click(window, "cfop-oll");
    assert!(exists(window, "oll-line"));
    click(window, "cfop-pll");
    assert!(exists(window, "pll-z-perm"));
    assert!(!exists(window, "oll-line"));

    let view = window.debug_bounds("viewport").unwrap();
    let list = window.debug_bounds("cfop-cases").unwrap();
    let apply = window.debug_bounds("apply-case").unwrap();
    let stage_tab = window.debug_bounds("cfop-oll").unwrap();
    assert!(view.bottom() < list.top());
    assert!(apply.bottom() <= px(550.));
    assert!(window.debug_bounds("pll-z-perm").unwrap().bottom() > list.bottom());
    window.simulate_event(ScrollEvent {
        position: list.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-3000.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    window.run_until_parked();
    let last_case = window.debug_bounds("pll-z-perm").unwrap();
    assert!(
        list.contains(&last_case.center()),
        "visible list {list:?}, last case {last_case:?}"
    );
    assert_eq!(window.debug_bounds("viewport"), Some(view));
    assert_eq!(window.debug_bounds("apply-case"), Some(apply));
    assert_eq!(window.debug_bounds("cfop-oll"), Some(stage_tab));
    click(window, "pll-z-perm");
    click(window, "apply-case");
    assert!(exists(window, "cube-10-Solved"));

    click(window, "controls-tab");
    assert!(exists(window, "algorithm-input"));
    assert!(exists(window, "matrix-row-1"));
}

#[gpui::test]
fn the_library_is_scrollable_at_full_zoom_on_a_short_window(cx: &mut TestAppContext) {
    let window = app(cx);
    window.simulate_resize(size(px(530.), px(550.)));
    window.run_until_parked();
    click(window, "algorithms-tab");
    click(window, "cfop-f2l");
    for _ in 0..10 {
        modified(window, "=");
    }
    assert!(window.debug_bounds("apply-case").unwrap().bottom() > px(550.));
    window.simulate_event(ScrollEvent {
        position: point(px(500.), px(500.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-4000.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    window.run_until_parked();
    assert!(window.debug_bounds("apply-case").unwrap().bottom() <= px(550.));
    click(window, "f2l-separated-pair");
    click(window, "apply-case");
    assert!(exists(window, "cube-8-Solved"));
}
