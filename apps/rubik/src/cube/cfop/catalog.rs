use crate::cube::{Turn, notation};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stage {
    #[default]
    Cross,
    F2l,
    Oll,
    Pll,
}

impl Stage {
    pub(crate) const ORDER: [Self; 4] = [Self::Cross, Self::F2l, Self::Oll, Self::Pll];

    pub(crate) fn tab(self) -> (&'static str, &'static str) {
        match self {
            Self::Cross => ("cfop-cross", "Cross"),
            Self::F2l => ("cfop-f2l", "F2L"),
            Self::Oll => ("cfop-oll", "OLL"),
            Self::Pll => ("cfop-pll", "PLL"),
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Cross => "Cross",
            Self::F2l => "First two layers",
            Self::Oll => "Orientation of the last layer",
            Self::Pll => "Permutation of the last layer",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Cross => "Align the four bottom edges with their side centers.",
            Self::F2l => "Build the cross on D first. These cases fill the front-right slot.",
            Self::Oll => "Orient the top edges first, then the corners.",
            Self::Pll => {
                "Move the top pieces into place, then turn U to align the sides if needed."
            }
        }
    }

    pub(crate) fn cases(self) -> &'static [Case] {
        match self {
            Self::Cross => &[],
            Self::F2l => F2L,
            Self::Oll => OLL,
            Self::Pll => PLL,
        }
    }
}

pub(crate) struct Case {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) notation: &'static str,
    pub(crate) description: &'static str,
}

impl Case {
    pub(crate) fn turns(&self) -> Vec<Turn> {
        notation::parse(self.notation).expect("built-in case must use valid cube notation")
    }
}

const F2L: &[Case] = &[
    Case {
        id: "f2l-right-insert",
        name: "Right insert",
        notation: "R U' R'",
        description: "Insert the UFL corner and UF edge through the right face. Both pieces show the front color on U.",
    },
    Case {
        id: "f2l-front-insert",
        name: "Front insert",
        notation: "F' U F",
        description: "Insert the UBR corner and UR edge through the front face. Both pieces show the right color on U.",
    },
    Case {
        id: "f2l-corner-in-slot",
        name: "Corner in the slot",
        notation: "R U R' U' R U R'",
        description: "Pair the UR edge with its twisted corner in the front-right slot. The corner's bottom color faces right.",
    },
    Case {
        id: "f2l-separated-pair",
        name: "Separated pair",
        notation: "U R U2 R' U R U' R'",
        description: "Join the UFR corner with its edge at UB. The corner shows the bottom color on U.",
    },
];

const OLL: &[Case] = &[
    Case {
        id: "oll-line",
        name: "Edge cross · Line",
        notation: "F R U R' U' F'",
        description: "Hold the oriented edges at UL and UR to turn a horizontal line into a cross.",
    },
    Case {
        id: "oll-elbow",
        name: "Edge cross · L-shape",
        notation: "Fw R U R' U' Fw'",
        description: "Hold the oriented edges at UF and UR. A wide front turn opens the sequence.",
    },
    Case {
        id: "oll-dot",
        name: "Edge cross · Dot",
        notation: "F R U R' U' F' Fw R U R' U' Fw'",
        description: "Build the cross when all four last-layer edges need flipping.",
    },
    Case {
        id: "oll-sune",
        name: "Sune",
        notation: "R U R' U R U2 R'",
        description: "Hold the single upward corner at UFL with the UFR corner's last-layer sticker facing front.",
    },
    Case {
        id: "oll-antisune",
        name: "Anti-Sune",
        notation: "R U2 R' U' R U' R'",
        description: "Hold the single upward corner at UBR with the UFR corner's last-layer sticker facing right.",
    },
    Case {
        id: "oll-h",
        name: "H",
        notation: "R U R' U R U' R' U R U2 R'",
        description: "Hold two last-layer corner stickers on the left face and two on the right face.",
    },
    Case {
        id: "oll-pi",
        name: "Pi",
        notation: "R U2 R2 U' R2 U' R2 U2 R",
        description: "Orient four corners with a matching pair of last-layer stickers on the left face and a single sticker on each of the front and back faces.",
    },
    Case {
        id: "oll-u",
        name: "U",
        notation: "R2 D R' U2 R D' R' U2 R'",
        description: "Hold the two upward corners in the back. The two other last-layer corner stickers face front.",
    },
    Case {
        id: "oll-t",
        name: "T",
        notation: "Rw U R' U' Rw' F R F'",
        description: "Hold the upward corners on the right. The two other last-layer corner stickers face front and back.",
    },
    Case {
        id: "oll-l",
        name: "L",
        notation: "F R' F' Rw U R U' Rw'",
        description: "Hold the upward corners at UBL and UFR. The two other last-layer corner stickers face front and right.",
    },
];

const PLL: &[Case] = &[
    Case {
        id: "pll-t-perm",
        name: "T perm",
        notation: "R U R' U' R' F R2 U' R' U' R U R' F'",
        description: "Swap the two right corners and the left and right edges of the top layer.",
    },
    Case {
        id: "pll-y-perm",
        name: "Y perm",
        notation: "F R U' R' U' R U R' F' R U R' U' R' F R F'",
        description: "Swap the diagonal UBL and UFR corners along with the UL and UB edges.",
    },
    Case {
        id: "pll-ua-perm",
        name: "Ua perm",
        notation: "M2 U M U2 M' U M2",
        description: "With UB fixed, send the edges from UF to UR, UR to UL, and UL to UF.",
    },
    Case {
        id: "pll-ub-perm",
        name: "Ub perm",
        notation: "M2 U' M U2 M' U' M2",
        description: "With UB fixed, send the edges from UF to UL, UL to UR, and UR to UF.",
    },
    Case {
        id: "pll-h-perm",
        name: "H perm",
        notation: "M2 U M2 U2 M2 U M2",
        description: "Swap both pairs of opposite last-layer edges.",
    },
    Case {
        id: "pll-z-perm",
        name: "Z perm",
        notation: "M2 U M2 U M' U2 M2 U2 M' U2",
        description: "Swap two pairs of adjacent edges. This version swaps UL with UB and UF with UR.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cube::{Cube, Face, Sticker, practice::Practice};

    #[test]
    fn cases_preserve_the_layers_solved_by_earlier_steps() {
        let solved = Cube::default();
        for stage in Stage::ORDER {
            for case in stage.cases() {
                let turns = case.turns();
                let changed = solved.changed_cubies(&turns);
                assert!(changed.contains(&true), "{}", case.name);
                for (cubie, affected) in solved.cubies().iter().zip(changed) {
                    let in_pair_slot =
                        stage == Stage::F2l && cubie.position[0] == 1 && cubie.position[2] == 1;
                    assert!(
                        !affected || cubie.position[1] == 1 || in_pair_slot,
                        "{}",
                        case.name
                    );
                }
            }
        }
    }

    #[test]
    fn oll_cases_have_the_expected_starting_edge_patterns() {
        let expected_edges = [2, 2, 0, 4, 4, 4, 4, 4, 4, 4];
        assert_eq!(OLL.len(), expected_edges.len());
        for (case, expected) in OLL.iter().zip(expected_edges) {
            let setup = Practice::new(case.id, &case.turns(), Sticker::Yellow).setup();
            let up_edges = setup.cubies().iter().filter(|cubie| {
                let [x, _, z] = cubie.position;
                x.abs() + z.abs() == 1 && cubie.sticker(Face::Up) == Some(Sticker::White)
            });
            assert_eq!(up_edges.count(), expected, "{}", case.name);
        }
    }

    #[test]
    fn all_practice_setups_solve_with_their_case() {
        for stage in Stage::ORDER {
            for case in stage.cases() {
                let turns = case.turns();
                let mut cube = Practice::new(case.id, &turns, Sticker::Yellow).setup();
                assert!(!cube.is_solved(), "{}", case.name);
                for turn in turns {
                    cube.apply(turn);
                }
                assert_eq!(cube, Cube::default(), "{}", case.name);
            }
        }
    }

    #[test]
    fn pll_cases_permute_pieces_without_changing_top_color() {
        let expected_pieces = [4, 4, 3, 3, 4, 4];
        assert_eq!(PLL.len(), expected_pieces.len());
        for (case, expected) in PLL.iter().zip(expected_pieces) {
            let mut cube = Cube::default();
            let turns = case.turns();
            let changed = cube.changed_cubies(&turns);
            assert_eq!(
                changed.into_iter().filter(|&affected| affected).count(),
                expected,
                "{}",
                case.name
            );
            for turn in turns {
                cube.apply(turn);
            }
            assert!(
                cube.cubies()
                    .iter()
                    .filter(|cubie| cubie.position[1] == 1)
                    .all(|cubie| cubie.sticker(Face::Up) == Some(Sticker::White)),
                "{}",
                case.name
            );
        }
    }
}
