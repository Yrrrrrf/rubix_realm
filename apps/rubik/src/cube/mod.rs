//! A fixed 3×3×3 cube with integer coordinates and sticker directions.

pub(crate) mod cfop;
mod moves;
pub(crate) mod notation;
mod pieces;
pub(crate) mod playback;
pub(crate) mod practice;

pub(crate) use moves::{Amount, Axis, MoveKind, Turn};
pub(crate) use pieces::{Cubie, Face, Sticker};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cube {
    cubies: [Cubie; 26],
}

impl Default for Cube {
    fn default() -> Self {
        Self {
            cubies: std::array::from_fn(|index| {
                // Skip the hidden core at grid index 13.
                let index = (index + usize::from(index >= 13)) as i8;
                Cubie::solved([index / 9 - 1, (index / 3) % 3 - 1, index % 3 - 1])
            }),
        }
    }
}

impl Cube {
    pub(crate) fn scrambled() -> Self {
        let mut rng = fastrand::Rng::new();
        let amounts = [Amount::Clockwise, Amount::Prime, Amount::Half];

        loop {
            let mut cube = Self::default();
            let mut previous_axis = None;
            for _ in 0..25 {
                let face = loop {
                    let face = Face::ALL[rng.usize(..Face::ALL.len())];
                    if Some(face.axis()) != previous_axis {
                        break face;
                    }
                };
                cube.apply(Turn {
                    kind: MoveKind::Face(face),
                    amount: amounts[rng.usize(..amounts.len())],
                });
                previous_axis = Some(face.axis());
            }
            if !cube.is_solved() {
                return cube;
            }
        }
    }

    pub(crate) fn cubies(&self) -> &[Cubie; 26] {
        &self.cubies
    }

    pub(crate) fn apply(&mut self, turn: Turn) {
        for cubie in &mut self.cubies {
            if turn.affects(cubie.position) {
                cubie.rotate(turn.axis(), turn.quarters());
            }
        }
    }

    /// Marks the original cubies whose position or sticker directions change.
    pub(crate) fn changed_cubies(&self, turns: &[Turn]) -> [bool; 26] {
        let mut result = self.clone();
        for &turn in turns {
            result.apply(turn);
        }
        // Moves preserve the array order, so each index keeps its cubie identity.
        std::array::from_fn(|index| self.cubies[index] != result.cubies[index])
    }

    pub(crate) fn is_solved(&self) -> bool {
        Face::ALL.into_iter().all(|face| {
            let center = self
                .cubies
                .iter()
                .find(|cubie| cubie.position == face.normal())
                .unwrap();
            let color = center.sticker(face).unwrap();
            self.cubies
                .iter()
                .filter_map(|cubie| cubie.sticker(face))
                .all(|sticker| sticker == color)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn run(sequence: &str) -> Cube {
        let mut cube = Cube::default();
        for turn in notation::parse(sequence).unwrap() {
            cube.apply(turn);
        }
        cube
    }

    #[test]
    fn clockwise_front_maps_the_upper_sticker_to_the_right() {
        let cube = run("F");
        let edge = cube
            .cubies()
            .iter()
            .find(|cubie| cubie.position == [1, 0, 1])
            .unwrap();
        assert_eq!(edge.sticker(Face::Right), Some(Sticker::White));
        assert_eq!(edge.sticker(Face::Front), Some(Sticker::Green));
        assert!(!cube.is_solved());
    }

    #[test]
    fn every_turn_obeys_inverse_and_half_turn_identities() {
        for movement in [
            "R", "L", "U", "D", "F", "B", "M", "E", "S", "x", "y", "z", "Rw", "Lw", "Uw", "Dw",
            "Fw", "Bw",
        ] {
            assert_eq!(
                run(&format!("{movement} {movement}'")),
                Cube::default(),
                "{movement}"
            );
            assert_eq!(
                run(&format!("{movement} {movement}")),
                run(&format!("{movement}2")),
                "{movement}"
            );
            assert_eq!(
                run(&format!("{movement}2 {movement}2")),
                Cube::default(),
                "{movement}"
            );
        }
    }

    #[test]
    fn slice_and_whole_cube_directions_match_standard_identities() {
        for (left, right) in [
            ("x", "R M' L'"),
            ("y", "U E' D'"),
            ("z", "F S B'"),
            ("Rw", "R M'"),
            ("Uw", "U E'"),
            ("Fw", "F S"),
            ("Lw", "L M"),
            ("Dw", "D E"),
            ("Bw", "B S'"),
            ("x' F x", "U"),
        ] {
            assert_eq!(run(left), run(right), "{left} = {right}");
        }
        assert!(run("x y z'").is_solved());
    }

    #[test]
    fn algorithms_preserve_cubie_and_sticker_invariants() {
        let sune = "R U R' U R U2 R'";
        let trigger = "R U R' U'";
        assert!(!run(sune).is_solved());
        assert_eq!(run(&format!("{sune} R U2 R' U' R U' R'")), Cube::default());
        assert_eq!(run(&[trigger; 6].join(" ")), Cube::default());
        let cube = run("Rw F' D2 E M' x y2 B L' S U Rw F' D2 E M' x y2 B L' S U");
        assert_eq!(
            cube.cubies()
                .iter()
                .map(|cubie| cubie.position)
                .collect::<HashSet<_>>()
                .len(),
            26
        );
        for face in Face::ALL {
            let stickers = cube
                .cubies()
                .iter()
                .filter(|cubie| cubie.sticker(face).is_some());
            assert_eq!(stickers.clone().count(), 9);
            assert!(
                stickers
                    .into_iter()
                    .all(|cubie| cubie.position[face.axis() as usize] == face.side())
            );
            let color = Cubie::solved(face.normal()).sticker(face).unwrap();
            assert_eq!(
                Face::ALL
                    .into_iter()
                    .flat_map(|side| cube
                        .cubies()
                        .iter()
                        .filter(move |cubie| cubie.sticker(side) == Some(color)))
                    .count(),
                9
            );
        }
    }
}
