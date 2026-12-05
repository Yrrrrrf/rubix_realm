//! CFOP planning against the cube's current center colors.

mod catalog;
mod f2l;
mod last_layer;
mod search;

pub(crate) use catalog::{Case, Stage};

use super::{Amount, Axis, Cube, Face, MoveKind, Sticker, Turn};

pub(crate) struct Plan {
    pub(crate) stages: Vec<StagePlan>,
    pub(crate) cross_color: Sticker,
}

pub(crate) struct StagePlan {
    pub(crate) stage: Stage,
    pub(crate) algorithms: Vec<Algorithm>,
}

pub(crate) struct Algorithm {
    pub(crate) name: String,
    pub(crate) turns: Vec<Turn>,
    pub(crate) setup: usize,
    pub(crate) alignment: usize,
}

impl Algorithm {
    fn new(name: impl Into<String>, turns: Vec<Turn>) -> Self {
        Self {
            name: name.into(),
            turns,
            setup: 0,
            alignment: 0,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PlanError {
    Prerequisite(Stage),
    NoRoute(Stage),
}

pub(crate) fn plan(
    cube: &Cube,
    only: Option<Stage>,
    cross_color: Sticker,
) -> Result<Plan, PlanError> {
    let mut cube = cube.clone();
    let orientation = cross_orientation(&cube, cross_color);
    if let Some(turn) = orientation {
        cube.apply(turn);
    }
    let goal = reference(&cube).ok_or(PlanError::NoRoute(Stage::Cross))?;
    let mut stages = Vec::new();
    for (index, stage) in Stage::ORDER.into_iter().enumerate() {
        if only.is_some_and(|only| only != stage) {
            continue;
        }
        if index > 0 {
            let previous = Stage::ORDER[index - 1];
            if !complete(&cube, &goal, previous) {
                return Err(PlanError::Prerequisite(previous));
            }
        }
        let mut algorithms = match stage {
            Stage::Cross => cross(&mut cube, &goal),
            Stage::F2l => f2l::solve(&mut cube, &goal),
            Stage::Oll => last_layer::orient(&mut cube, &goal),
            Stage::Pll => last_layer::permute(&mut cube, &goal),
        }
        .ok_or(PlanError::NoRoute(stage))?;
        if !complete(&cube, &goal, stage) {
            return Err(PlanError::NoRoute(stage));
        }
        if stages.is_empty()
            && let Some(turn) = orientation
        {
            let mut setup = Algorithm::new(
                format!("Put the {} center on D", cross_color.name().to_lowercase()),
                vec![turn],
            );
            setup.setup = 1;
            algorithms.insert(0, setup);
        }
        stages.push(StagePlan { stage, algorithms });
    }
    Ok(Plan {
        stages,
        cross_color,
    })
}

pub(crate) fn cross_orientation(cube: &Cube, color: Sticker) -> Option<Turn> {
    let face = Face::ALL
        .into_iter()
        .zip(center_colors(cube))
        .find_map(|(face, center)| (center == color).then_some(face))?;
    let (axis, amount) = match face {
        Face::Down => return None,
        Face::Up => (Axis::X, Amount::Half),
        Face::Front => (Axis::X, Amount::Prime),
        Face::Back => (Axis::X, Amount::Clockwise),
        Face::Right => (Axis::Z, Amount::Clockwise),
        Face::Left => (Axis::Z, Amount::Prime),
    };
    Some(Turn {
        kind: MoveKind::Rotation(axis),
        amount,
    })
}

/// Mark the selected center and its four edges regardless of their current positions.
pub(crate) fn cross_highlights(cube: &Cube, color: Sticker) -> [bool; 26] {
    cube.cubies().map(|cubie| {
        cubie
            .position
            .iter()
            .filter(|&&coordinate| coordinate != 0)
            .count()
            <= 2
            && Face::ALL
                .into_iter()
                .any(|face| cubie.sticker(face) == Some(color))
    })
}

fn reference(cube: &Cube) -> Option<Cube> {
    let centers = center_colors(cube);
    let tilts = [
        None,
        Some((Axis::X, Amount::Clockwise)),
        Some((Axis::X, Amount::Half)),
        Some((Axis::X, Amount::Prime)),
        Some((Axis::Z, Amount::Clockwise)),
        Some((Axis::Z, Amount::Prime)),
    ];
    for tilt in tilts {
        let mut goal = Cube::default();
        if let Some((axis, amount)) = tilt {
            goal.apply(Turn {
                kind: MoveKind::Rotation(axis),
                amount,
            });
        }
        for _ in 0..4 {
            if center_colors(&goal) == centers {
                return Some(goal);
            }
            goal.apply(Turn {
                kind: MoveKind::Rotation(Axis::Y),
                amount: Amount::Clockwise,
            });
        }
    }
    None
}

fn center_colors(cube: &Cube) -> [Sticker; 6] {
    Face::ALL.map(|face| {
        cube.cubies()
            .iter()
            .find(|cubie| cubie.position == face.normal())
            .and_then(|cubie| cubie.sticker(face))
            .unwrap()
    })
}

fn side_coordinates([x, _, z]: [i8; 3]) -> i8 {
    x.abs() + z.abs()
}

fn cross_edges(goal: &Cube) -> [usize; 4] {
    goal.cubies()
        .iter()
        .enumerate()
        .filter_map(|(index, cubie)| {
            (cubie.position[1] == -1 && side_coordinates(cubie.position) == 1).then_some(index)
        })
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

fn complete(cube: &Cube, goal: &Cube, stage: Stage) -> bool {
    match stage {
        Stage::Cross => cross_edges(goal)
            .into_iter()
            .all(|index| cube.cubies()[index] == goal.cubies()[index]),
        Stage::F2l => cube
            .cubies()
            .iter()
            .zip(goal.cubies())
            .all(|(actual, target)| target.position[1] > 0 || actual == target),
        Stage::Oll => {
            complete(cube, goal, Stage::F2l) && last_layer::up_oriented(cube, goal, |_| true)
        }
        Stage::Pll => cube == goal,
    }
}

const AMOUNTS: [Amount; 3] = [Amount::Clockwise, Amount::Prime, Amount::Half];
const UP_SETUPS: [Option<Turn>; 4] = [
    None,
    Some(face_turn(Face::Up, Amount::Clockwise)),
    Some(face_turn(Face::Up, Amount::Prime)),
    Some(face_turn(Face::Up, Amount::Half)),
];

const fn face_turn(face: Face, amount: Amount) -> Turn {
    Turn {
        kind: MoveKind::Face(face),
        amount,
    }
}

fn apply(cube: &mut Cube, turns: &[Turn]) {
    for &turn in turns {
        cube.apply(turn);
    }
}

fn cross(cube: &mut Cube, goal: &Cube) -> Option<Vec<Algorithm>> {
    let edges = cross_edges(goal);
    let actions: Vec<_> = Face::ALL
        .into_iter()
        .flat_map(|face| AMOUNTS.map(|amount| vec![face_turn(face, amount)]))
        .collect();
    let turns = search::route(
        search::project(cube, goal, edges),
        search::project(goal, goal, edges),
        &actions,
    )?;
    apply(cube, &turns);
    Some(if turns.is_empty() {
        Vec::new()
    } else {
        vec![Algorithm::new("Align the four cross edges", turns)]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cube::notation;

    #[test]
    fn every_stage_solves_its_goal_on_seeded_scrambles_and_rotated_centers() {
        let mut rng = fastrand::Rng::with_seed(42);
        for run in 0..80 {
            let mut cube = Cube::default();
            for _ in 0..32 {
                let face = rng.choice(Face::ALL).unwrap();
                let amount = rng.choice(AMOUNTS).unwrap();
                cube.apply(face_turn(face, amount));
            }
            if run % 3 == 0 {
                apply(
                    &mut cube,
                    &notation::parse("M E' S2 x Rw' y Uw2 z'").unwrap(),
                );
            }
            let color = Sticker::ALL[run % Sticker::ALL.len()];
            let mut oriented = cube.clone();
            if let Some(turn) = cross_orientation(&oriented, color) {
                oriented.apply(turn);
            }
            let goal = reference(&oriented).unwrap();
            let solution = plan(&cube, None, color)
                .unwrap_or_else(|error| panic!("scramble {run}: {error:?}"));
            assert_eq!(
                solution
                    .stages
                    .iter()
                    .map(|stage| stage.stage)
                    .collect::<Vec<_>>(),
                Stage::ORDER
            );
            for stage in solution.stages {
                for algorithm in stage.algorithms {
                    apply(&mut cube, &algorithm.turns);
                }
                assert!(
                    complete(&cube, &goal, stage.stage),
                    "scramble {run}: {:?}",
                    stage.stage
                );
            }
            assert!(cube.is_solved());
            assert_eq!(center_colors(&cube)[Face::Down as usize], color);
        }
    }

    #[test]
    fn single_stage_checks_prerequisites_and_recognizes_a_named_case() {
        let mut cube = Cube::default();
        apply(&mut cube, &notation::parse("R").unwrap());
        assert!(matches!(
            plan(&cube, Some(Stage::F2l), Sticker::Yellow),
            Err(PlanError::Prerequisite(Stage::Cross))
        ));
        let case = Stage::Oll
            .cases()
            .iter()
            .find(|case| case.id == "oll-sune")
            .unwrap();
        let setup =
            crate::cube::practice::Practice::new(case.id, &case.turns(), Sticker::Yellow).setup();
        let solution = plan(&setup, Some(Stage::Oll), Sticker::Yellow).unwrap();
        assert_eq!(solution.stages.len(), 1);
        assert_eq!(solution.stages[0].algorithms[0].name, "Sune");
    }

    #[test]
    fn cross_only_places_the_chosen_color_for_the_next_f2l_stage() {
        for color in Sticker::ALL {
            let mut cube = Cube::default();
            apply(&mut cube, &notation::parse("R U F D2 L' B x' M").unwrap());
            assert_eq!(
                cross_highlights(&cube, color)
                    .into_iter()
                    .filter(|&piece| piece)
                    .count(),
                5
            );
            for stage in [Stage::Cross, Stage::F2l] {
                let solution = plan(&cube, Some(stage), color).unwrap();
                assert_eq!(solution.cross_color, color);
                assert_eq!(solution.stages.len(), 1);
                for algorithm in &solution.stages[0].algorithms {
                    apply(&mut cube, &algorithm.turns);
                }
                assert_eq!(center_colors(&cube)[Face::Down as usize], color);
                assert!(complete(&cube, &reference(&cube).unwrap(), stage));
            }
        }
    }
}
