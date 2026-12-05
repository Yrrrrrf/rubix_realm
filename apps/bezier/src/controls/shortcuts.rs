use gpui::{App, KeyBinding, actions};

actions!(bezier, [Reset]);

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("c", Reset, None)]);
}
