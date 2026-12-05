use super::{Amount, Axis, Face, MoveKind, Turn};

pub(crate) fn face(letter: char) -> Option<Face> {
    Some(match letter.to_ascii_uppercase() {
        'R' => Face::Right,
        'L' => Face::Left,
        'U' => Face::Up,
        'D' => Face::Down,
        'F' => Face::Front,
        'B' => Face::Back,
        _ => return None,
    })
}

/// The position in a diagnostic is a one-based character index.
pub(crate) fn parse(text: &str) -> Result<Vec<Turn>, String> {
    let mut characters = text.chars().enumerate().peekable();
    let mut turns = Vec::new();
    while let Some((index, letter)) = characters.next() {
        if letter.is_whitespace() {
            continue;
        }

        let kind = if let Some(face) = face(letter) {
            if letter.is_ascii_lowercase() || characters.next_if(|&(_, c)| c == 'w').is_some() {
                MoveKind::Wide(face)
            } else {
                MoveKind::Face(face)
            }
        } else {
            match letter {
                'M' => MoveKind::Slice(Axis::X),
                'E' => MoveKind::Slice(Axis::Y),
                'S' => MoveKind::Slice(Axis::Z),
                'x' => MoveKind::Rotation(Axis::X),
                'y' => MoveKind::Rotation(Axis::Y),
                'z' => MoveKind::Rotation(Axis::Z),
                _ => return Err(format!("Unexpected {letter:?} at character {}.", index + 1)),
            }
        };

        let amount = match characters.next_if(|&(_, c)| matches!(c, '\'' | '’' | '′' | '2')) {
            Some((_, '2')) => Amount::Half,
            Some(_) => Amount::Prime,
            None => Amount::Clockwise,
        };
        turns.push(Turn { kind, amount });
    }
    Ok(turns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_turns_slices_wide_moves_and_rotations() {
        let turns = parse("RUR’ U′\nL2 D F B M E S x y2 z' Rw2 l").unwrap();
        let canonical = turns
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(canonical, "R U R' U' L2 D F B M E S x y2 z' Rw2 Lw");
        assert_eq!(parse(&canonical), Ok(turns));
    }

    #[test]
    fn rejects_invalid_letters_and_suffixes_at_their_position() {
        assert_eq!(
            parse("\u{2003}R′ Q").unwrap_err(),
            "Unexpected 'Q' at character 5."
        );
        for invalid in ["R3", "'R", "R''", "R22", "ww", "R 2", "M w"] {
            assert!(parse(invalid).is_err(), "{invalid}");
        }
        assert_eq!(parse(" \n"), Ok(Vec::new()));
    }
}
