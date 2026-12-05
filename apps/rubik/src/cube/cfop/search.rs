use std::collections::{HashMap, hash_map::Entry};

use crate::cube::{Cube, Face, Turn, pieces::Position};

/// A distinguished sticker gives the position and orientation of an edge or corner.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) struct Piece {
    position: Position,
    normal: Position,
}

pub(super) fn project<const N: usize>(cube: &Cube, goal: &Cube, indices: [usize; N]) -> [Piece; N] {
    indices.map(|index| {
        let color = Face::ALL
            .into_iter()
            .find_map(|face| goal.cubies()[index].sticker(face))
            .unwrap();
        let cubie = cube.cubies()[index];
        let face = Face::ALL
            .into_iter()
            .find(|&face| cubie.sticker(face) == Some(color))
            .unwrap();
        Piece {
            position: cubie.position,
            normal: face.normal(),
        }
    })
}

type State<const N: usize> = [Piece; N];
type Parents<const N: usize> = HashMap<State<N>, Option<(State<N>, usize)>>;

/// Search both ways in the coordinates of just the pieces required by this stage.
pub(super) fn route<const N: usize>(
    start: State<N>,
    goal: State<N>,
    actions: &[Vec<Turn>],
) -> Option<Vec<Turn>> {
    if start == goal {
        return Some(Vec::new());
    }
    let (mut left, mut right) = (vec![start], vec![goal]);
    let (mut from_start, mut from_goal) = (
        HashMap::from([(start, None)]),
        HashMap::from([(goal, None)]),
    );
    while !left.is_empty() && !right.is_empty() {
        let meeting = if left.len() <= right.len() {
            expand(&mut left, &mut from_start, &from_goal, actions)
        } else {
            expand(&mut right, &mut from_goal, &from_start, actions)
        };
        if let Some(meeting) = meeting {
            let before = trace(meeting, &from_start);
            let after = trace(meeting, &from_goal);
            return Some(
                before
                    .into_iter()
                    .rev()
                    .flat_map(|index| actions[index].iter().copied())
                    .chain(
                        after.into_iter().flat_map(|index| {
                            actions[index].iter().rev().map(|turn| turn.inverse())
                        }),
                    )
                    .collect(),
            );
        }
    }
    None
}

fn expand<const N: usize>(
    frontier: &mut Vec<State<N>>,
    seen: &mut Parents<N>,
    other: &Parents<N>,
    actions: &[Vec<Turn>],
) -> Option<State<N>> {
    let mut next = Vec::new();
    for state in frontier.drain(..) {
        for (index, action) in actions.iter().enumerate() {
            let neighbor = state.map(|mut piece| {
                for &turn in action {
                    if turn.affects(piece.position) {
                        piece.position = turn.axis().rotate(piece.position, turn.quarters());
                        piece.normal = turn.axis().rotate(piece.normal, turn.quarters());
                    }
                }
                piece
            });
            if let Entry::Vacant(entry) = seen.entry(neighbor) {
                entry.insert(Some((state, index)));
                if other.contains_key(&neighbor) {
                    return Some(neighbor);
                }
                next.push(neighbor);
            }
        }
    }
    *frontier = next;
    None
}

fn trace<const N: usize>(mut state: State<N>, parents: &Parents<N>) -> Vec<usize> {
    let mut actions = Vec::new();
    while let Some((parent, action)) = parents[&state] {
        actions.push(action);
        state = parent;
    }
    actions
}
