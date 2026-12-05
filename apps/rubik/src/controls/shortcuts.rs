use gpui::{App, Context, KeyBinding, KeyDownEvent, Window, actions};

use crate::{
    RubikApp,
    cube::{Amount, Axis, MoveKind, Turn, notation},
};

actions!(rubik, [PlayAlgorithm, ApplyMatrix]);

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", PlayAlgorithm, Some(super::algorithm::KEY_CONTEXT)),
        KeyBinding::new("enter", ApplyMatrix, Some(super::matrix::KEY_CONTEXT)),
    ]);
}

pub(crate) fn viewport_key(
    app: &mut RubikApp,
    event: &KeyDownEvent,
    _: &mut Window,
    cx: &mut Context<RubikApp>,
) {
    let stroke = &event.keystroke;
    let modifiers = stroke.modifiers;
    if event.is_held
        || modifiers.control
        || modifiers.alt
        || modifiers.platform
        || modifiers.function
    {
        return;
    }
    let letter = match stroke.key.as_bytes() {
        &[letter] => char::from(letter).to_ascii_lowercase(),
        _ => return,
    };
    let kind = if let Some(face) = notation::face(letter) {
        MoveKind::Face(face)
    } else {
        match letter {
            'm' => MoveKind::Slice(Axis::X),
            'e' => MoveKind::Slice(Axis::Y),
            's' => MoveKind::Slice(Axis::Z),
            'x' => MoveKind::Rotation(Axis::X),
            'y' => MoveKind::Rotation(Axis::Y),
            'z' => MoveKind::Rotation(Axis::Z),
            _ => return,
        }
    };
    let amount = if modifiers.shift {
        Amount::Prime
    } else {
        Amount::Clockwise
    };
    app.enqueue([Turn { kind, amount }], cx);
    cx.stop_propagation();
}
