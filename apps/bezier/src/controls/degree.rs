use gpui::{
    ClickEvent, Context, FocusHandle, IntoElement, KeyDownEvent, Modifiers, Pixels, Role,
    ScrollHandle, SharedString, Subscription, Window, anchored, deferred, div, point, prelude::*,
    px, rgb,
};
use gwa_ui::dp;

use crate::{
    BezierApp,
    curve::{MAX_POINTS, MIN_POINTS},
};

pub(crate) struct DegreePicker {
    focus: FocusHandle,
    scroll: ScrollHandle,
    highlighted: Option<usize>,
    _blur: Subscription,
}

impl DegreePicker {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<BezierApp>) -> Self {
        let focus = cx.focus_handle().tab_index(0).tab_stop(true);
        let blur = cx.on_blur(&focus, window, |app, _, cx| dismiss(app, cx));
        Self {
            focus,
            scroll: ScrollHandle::new(),
            highlighted: None,
            _blur: blur,
        }
    }

    pub(crate) fn close(&mut self) {
        self.highlighted = None;
    }

    fn highlight(&mut self, count: usize) {
        self.highlighted = Some(count);
        self.scroll.scroll_to_item(count - MIN_POINTS);
    }
}

fn degree_name(points: usize) -> SharedString {
    let degree = points - 1;
    match degree {
        2 => "Quadratic (2)".into(),
        3 => "Cubic (3)".into(),
        4 => "Quartic (4)".into(),
        5 => "Quintic (5)".into(),
        _ => format!("Degree {degree}").into(),
    }
}

fn dismiss(app: &mut BezierApp, cx: &mut Context<BezierApp>) {
    if app.degree_picker.highlighted.is_some() {
        app.degree_picker.close();
        cx.notify();
    }
}

fn select(app: &mut BezierApp, count: usize, cx: &mut Context<BezierApp>) {
    app.chain.select_count(count);
    app.degree_picker.close();
    cx.notify();
}

fn highlight(app: &mut BezierApp, count: usize, cx: &mut Context<BezierApp>) {
    app.degree_picker.highlight(count);
    app.viewport.hover_position = None;
    cx.notify();
}

fn on_key_down(
    app: &mut BezierApp,
    event: &KeyDownEvent,
    _: &mut Window,
    cx: &mut Context<BezierApp>,
) {
    if event.keystroke.modifiers != Modifiers::default() {
        return;
    }

    let count = app.degree_picker.highlighted;
    let next = match (count, event.keystroke.key.as_str()) {
        (Some(count), "up") => (count - 1).max(MIN_POINTS),
        (Some(count), "down") => (count + 1).min(MAX_POINTS),
        (Some(_), "home") => MIN_POINTS,
        (Some(_), "end") => MAX_POINTS,
        (None, "up" | "down") => app.chain.selected_count(),
        (Some(_), "escape") => {
            dismiss(app, cx);
            cx.stop_propagation();
            return;
        }
        _ => return,
    };
    highlight(app, next, cx);
    cx.stop_propagation();
}

pub(super) fn element(
    app: &BezierApp,
    window: &Window,
    cx: &mut Context<BezierApp>,
) -> impl IntoElement {
    let count = app.chain.selected_count();
    let open = app.degree_picker.highlighted.is_some();
    let rem = window.rem_size();
    let viewport = window.viewport_size();
    let width = dp(214.)
        .to_pixels(rem)
        .min((viewport.width - dp(48.).to_pixels(rem)).max(px(1.)));
    let menu_height = dp(452.)
        .to_pixels(rem)
        .min((viewport.height - dp(60.).to_pixels(rem)).max(px(1.)));

    let trigger = div()
        .id("degree-selector")
        .debug_selector(|| "degree-selector".into())
        .role(Role::ComboBox)
        .aria_label("Bézier degree")
        .aria_value(format!("{} · {count} points", degree_name(count)))
        .aria_expanded(open)
        .track_focus(&app.degree_picker.focus)
        .flex()
        .items_center()
        .justify_between()
        .gap(dp(6.))
        .w(width)
        .h(dp(36.))
        .px(dp(10.))
        .rounded(dp(7.))
        .border_1()
        .border_color(rgb(0xd8dfeb))
        .bg(rgb(0xffffff))
        .text_size(dp(13.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(0xf6f5ff)))
        .focus_visible(|style| style.border_color(rgb(0x6d4fd6)))
        .on_key_down(cx.listener(on_key_down))
        .on_click(cx.listener(
            |app, event, _, cx| match (app.degree_picker.highlighted, event) {
                (Some(count), ClickEvent::Keyboard(_)) => select(app, count, cx),
                (Some(_), _) => dismiss(app, cx),
                (None, _) => highlight(app, app.chain.selected_count(), cx),
            },
        ))
        .child(
            div()
                .min_w_0()
                .truncate()
                .debug_selector(move || format!("control-count-{count}"))
                .child(format!("{} · {count} points", degree_name(count))),
        )
        .child(div().flex_none().child(if open { "▴" } else { "▾" }));

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(dp(8.))
        .child(div().text_size(dp(13.)).child("Degree"))
        .child(
            div()
                .relative()
                .child(trigger)
                .children(app.degree_picker.highlighted.map(|highlighted| {
                    deferred(
                        anchored()
                            .offset(point(px(0.), dp(6.).to_pixels(rem)))
                            .snap_to_window_with_margin(dp(8.).to_pixels(rem))
                            .child(menu(app, highlighted, width, menu_height, cx)),
                    )
                })),
        )
}

fn menu(
    app: &BezierApp,
    highlighted: usize,
    width: Pixels,
    height: Pixels,
    cx: &mut Context<BezierApp>,
) -> impl IntoElement {
    let selected = app.chain.selected_count();
    div()
        .id("degree-options")
        .debug_selector(|| "degree-options".into())
        .role(Role::ListBox)
        .aria_label("Bézier degrees")
        .occlude()
        .w(width)
        .max_h(height)
        .p(dp(4.))
        .rounded(dp(8.))
        .border_1()
        .border_color(rgb(0xd8dfeb))
        .bg(rgb(0xffffff))
        .shadow_lg()
        .overflow_y_scroll()
        .track_scroll(&app.degree_picker.scroll)
        .on_mouse_down_out(cx.listener(|app, _, _, cx| {
            dismiss(app, cx);
            cx.stop_propagation();
        }))
        .children((MIN_POINTS..=MAX_POINTS).map(|count| {
            let name = degree_name(count);
            div()
                .id(count)
                .debug_selector(move || format!("degree-option-{}", count - 1))
                .role(Role::ListBoxOption)
                .aria_label(format!("{name}, {count} points"))
                .aria_selected(selected == count)
                .flex()
                .items_center()
                .justify_between()
                .gap(dp(4.))
                .w_full()
                .px(dp(8.))
                .py(dp(6.))
                .rounded(dp(5.))
                .text_size(dp(13.))
                .cursor_pointer()
                .when(highlighted == count, |row| row.bg(rgb(0xe9e4fa)))
                .hover(|style| style.bg(rgb(0xf0ecfb)))
                .on_click(cx.listener(move |app, _, _, cx| select(app, count, cx)))
                .child(div().min_w_0().truncate().child(name))
                .child(
                    div()
                        .flex_none()
                        .text_size(dp(12.))
                        .text_color(rgb(0x536075))
                        .child(format!("{count} points")),
                )
        }))
}
