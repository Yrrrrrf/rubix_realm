use crate::cube::{Cube, Face, Turn};

use super::{Algorithm, Case, Stage, UP_SETUPS, apply, complete, side_coordinates};

pub(super) fn up_oriented(cube: &Cube, goal: &Cube, include: impl Fn(i8) -> bool) -> bool {
    let color = goal
        .cubies()
        .iter()
        .find(|cubie| cubie.position == Face::Up.normal())
        .and_then(|cubie| cubie.sticker(Face::Up));
    cube.cubies()
        .iter()
        .filter(|cubie| cubie.position[1] == 1 && include(side_coordinates(cubie.position)))
        .all(|cubie| cubie.sticker(Face::Up) == color)
}

pub(super) fn orient(cube: &mut Cube, goal: &Cube) -> Option<Vec<Algorithm>> {
    let mut algorithms = Vec::new();
    // The first three library cases build the upper cross. The rest orient corners.
    let (edges, corners) = Stage::Oll.cases().split_at(3);
    if !up_oriented(cube, goal, |sides| sides == 1) {
        let algorithm = match_case(cube, edges, false, |cube| {
            complete(cube, goal, Stage::F2l) && up_oriented(cube, goal, |sides| sides == 1)
        })?;
        apply(cube, &algorithm.turns);
        algorithms.push(algorithm);
    }
    if !complete(cube, goal, Stage::Oll) {
        let algorithm = match_case(cube, corners, false, |cube| {
            complete(cube, goal, Stage::Oll)
        })?;
        apply(cube, &algorithm.turns);
        algorithms.push(algorithm);
    }
    Some(algorithms)
}

pub(super) fn permute(cube: &mut Cube, goal: &Cube) -> Option<Vec<Algorithm>> {
    let mut algorithms = Vec::new();
    if cube == goal {
        return Some(algorithms);
    }
    if let Some(turn) = align(cube, |cube| cube == goal) {
        cube.apply(turn);
        return Some(vec![Algorithm::new("Align the upper layer", vec![turn])]);
    }

    // T and Y place adjacent or diagonal corners. The four edge permutations follow.
    let (corners, edges) = Stage::Pll.cases().split_at(2);
    let corners_placed = |cube: &Cube| {
        complete(cube, goal, Stage::Oll)
            && cube
                .cubies()
                .iter()
                .zip(goal.cubies())
                .all(|(actual, target)| {
                    target.position[1] != 1
                        || side_coordinates(target.position) != 2
                        || actual == target
                })
    };
    if !corners_placed(cube) {
        let algorithm = if let Some(turn) = align(cube, corners_placed) {
            Algorithm::new("Align the upper corners", vec![turn])
        } else {
            match_case(cube, corners, true, corners_placed)?
        };
        apply(cube, &algorithm.turns);
        algorithms.push(algorithm);
    }
    if cube != goal {
        let algorithm = match_case(cube, edges, true, |cube| cube == goal)?;
        apply(cube, &algorithm.turns);
        algorithms.push(algorithm);
    }
    Some(algorithms)
}

fn align(cube: &Cube, goal: impl Fn(&Cube) -> bool) -> Option<Turn> {
    UP_SETUPS.into_iter().flatten().find(|&turn| {
        let mut rotated = cube.clone();
        rotated.apply(turn);
        goal(&rotated)
    })
}

fn match_case(
    cube: &Cube,
    cases: &[Case],
    allow_alignment: bool,
    goal: impl Fn(&Cube) -> bool,
) -> Option<Algorithm> {
    let alignments = if allow_alignment {
        &UP_SETUPS[..]
    } else {
        &UP_SETUPS[..1]
    };
    let mut best: Option<Algorithm> = None;
    for case in cases {
        let turns = case.turns();
        for setup in UP_SETUPS {
            let mut candidate = cube.clone();
            if let Some(setup) = setup {
                candidate.apply(setup);
            }
            apply(&mut candidate, &turns);
            for &alignment in alignments {
                let len =
                    turns.len() + usize::from(setup.is_some()) + usize::from(alignment.is_some());
                if best.as_ref().is_some_and(|best| best.turns.len() <= len) {
                    continue;
                }
                let mut aligned = candidate.clone();
                if let Some(alignment) = alignment {
                    aligned.apply(alignment);
                }
                if goal(&aligned) {
                    best = Some(Algorithm {
                        name: case.name.into(),
                        turns: setup
                            .into_iter()
                            .chain(turns.iter().copied())
                            .chain(alignment)
                            .collect(),
                        setup: usize::from(setup.is_some()),
                        alignment: usize::from(alignment.is_some()),
                    });
                }
            }
        }
    }
    best
}
