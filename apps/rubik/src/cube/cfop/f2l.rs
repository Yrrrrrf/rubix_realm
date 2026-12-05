use crate::cube::{Axis, Cube, Face, MoveKind, Turn, pieces::Position};

use super::{AMOUNTS, Algorithm, Stage, UP_SETUPS, apply, complete, face_turn, search};

const SLOTS: [&str; 4] = ["Front-right", "Back-right", "Back-left", "Front-left"];

pub(super) fn solve(cube: &mut Cube, goal: &Cube) -> Option<Vec<Algorithm>> {
    let slots = [0, 1, 2, 3].map(|yaw| pair_indices(goal, yaw));
    let mut algorithms = Vec::new();
    for (slot, pair) in slots.into_iter().enumerate() {
        if is_placed(cube, goal, pair) {
            continue;
        }
        let algorithm = named_insert(cube, goal, &slots[..=slot], slot).or_else(|| {
            // U turns and slot triggers preserve the cross. Triggering only unlocked
            // slots also preserves every pair inserted earlier in this solve.
            let actions = pair_actions(slot..SLOTS.len());
            let turns = search::route(
                search::project(cube, goal, pair),
                search::project(goal, goal, pair),
                &actions,
            )?;
            let setup = turns
                .iter()
                .take_while(|turn| turn.kind == MoveKind::Face(Face::Up))
                .count();
            let mut algorithm = Algorithm::new(format!("{} · Pair and insert", SLOTS[slot]), turns);
            algorithm.setup = setup;
            Some(algorithm)
        })?;
        apply(cube, &algorithm.turns);
        algorithms.push(algorithm);
    }
    Some(algorithms)
}

fn pair_indices(goal: &Cube, yaw: i8) -> [usize; 2] {
    [[1, -1, 1], [1, 0, 1]].map(|position| {
        let target = Axis::Y.rotate(position, yaw);
        goal.cubies()
            .iter()
            .position(|cubie| cubie.position == target)
            .unwrap()
    })
}

fn is_placed(cube: &Cube, goal: &Cube, pair: [usize; 2]) -> bool {
    pair.into_iter()
        .all(|index| cube.cubies()[index] == goal.cubies()[index])
}

fn named_insert(cube: &Cube, goal: &Cube, locked: &[[usize; 2]], slot: usize) -> Option<Algorithm> {
    for setup in UP_SETUPS {
        for case in Stage::F2l.cases() {
            let turns: Vec<_> = setup
                .into_iter()
                .chain(
                    case.turns()
                        .into_iter()
                        .map(|turn| rotate_face(turn, slot as i8)),
                )
                .collect();
            let mut result = cube.clone();
            apply(&mut result, &turns);
            if locked.iter().all(|&pair| is_placed(&result, goal, pair))
                && complete(&result, goal, Stage::Cross)
            {
                let mut algorithm =
                    Algorithm::new(format!("{} · {}", SLOTS[slot], case.name), turns);
                algorithm.setup = usize::from(setup.is_some());
                return Some(algorithm);
            }
        }
    }
    None
}

fn rotate_face(turn: Turn, yaw: i8) -> Turn {
    let MoveKind::Face(face) = turn.kind else {
        unreachable!("F2L uses outer face turns")
    };
    let normal: Position = Axis::Y.rotate(face.normal(), yaw);
    let face = Face::ALL
        .into_iter()
        .find(|face| face.normal() == normal)
        .unwrap();
    face_turn(face, turn.amount)
}

fn pair_actions(slots: std::ops::Range<usize>) -> Vec<Vec<Turn>> {
    use crate::cube::Amount::{Clockwise, Prime};

    let mut actions: Vec<_> = AMOUNTS
        .map(|amount| vec![face_turn(Face::Up, amount)])
        .into();
    for slot in slots {
        for opening in [
            face_turn(Face::Right, Clockwise),
            face_turn(Face::Front, Prime),
        ] {
            let opening = rotate_face(opening, slot as i8);
            actions.extend(
                AMOUNTS.map(|amount| vec![opening, face_turn(Face::Up, amount), opening.inverse()]),
            );
        }
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_trigger_preserves_the_cross_and_the_other_slots() {
        let solved = Cube::default();
        for slot in 0..SLOTS.len() {
            for turns in pair_actions(slot..slot + 1) {
                let mut cube = solved.clone();
                apply(&mut cube, &turns);
                assert!(complete(&cube, &solved, Stage::Cross), "{slot}: {turns:?}");
                for other in (0..SLOTS.len()).filter(|&other| other != slot) {
                    assert!(
                        is_placed(&cube, &solved, pair_indices(&solved, other as i8)),
                        "{slot}: {turns:?} touched {other}"
                    );
                }
            }
        }
    }
}
