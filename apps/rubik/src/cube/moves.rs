use std::fmt;

use super::pieces::{Face, Position};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub(crate) const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    /// Indices of the other two coordinates in right-handed order.
    pub(crate) fn plane(self) -> (usize, usize) {
        match self {
            Self::X => (1, 2),
            Self::Y => (2, 0),
            Self::Z => (0, 1),
        }
    }

    pub(super) fn rotate(self, mut point: Position, quarters: i8) -> Position {
        let (a, b) = self.plane();
        for _ in 0..quarters.rem_euclid(4) {
            (point[a], point[b]) = (-point[b], point[a]);
        }
        point
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoveKind {
    Face(Face),
    Wide(Face),
    Slice(Axis),
    Rotation(Axis),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Amount {
    Clockwise,
    Prime,
    Half,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Turn {
    pub(crate) kind: MoveKind,
    pub(crate) amount: Amount,
}

impl Turn {
    pub(crate) fn inverse(self) -> Self {
        let amount = match self.amount {
            Amount::Clockwise => Amount::Prime,
            Amount::Prime => Amount::Clockwise,
            Amount::Half => Amount::Half,
        };
        Self { amount, ..self }
    }

    pub(crate) fn axis(self) -> Axis {
        match self.kind {
            MoveKind::Face(face) | MoveKind::Wide(face) => face.axis(),
            MoveKind::Slice(axis) | MoveKind::Rotation(axis) => axis,
        }
    }

    pub(crate) fn includes_layer(self, layer: i8) -> bool {
        match self.kind {
            MoveKind::Face(face) => layer == face.side(),
            MoveKind::Wide(face) => layer == face.side() || layer == 0,
            MoveKind::Slice(_) => layer == 0,
            MoveKind::Rotation(_) => true,
        }
    }

    pub(crate) fn affects(self, position: Position) -> bool {
        self.includes_layer(position[self.axis() as usize])
    }

    pub(crate) fn quarters(self) -> i8 {
        // Clockwise is viewed from outside the named face. M follows L, E follows D, S follows F.
        let direction = match self.kind {
            MoveKind::Face(face) | MoveKind::Wide(face) => -face.side(),
            MoveKind::Slice(Axis::X | Axis::Y) => 1,
            MoveKind::Slice(Axis::Z) | MoveKind::Rotation(_) => -1,
        };
        direction
            * match self.amount {
                Amount::Clockwise => 1,
                Amount::Prime => -1,
                Amount::Half => 2,
            }
    }
}

impl fmt::Display for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let face_symbol = |face| match face {
            Face::Right => "R",
            Face::Left => "L",
            Face::Up => "U",
            Face::Down => "D",
            Face::Front => "F",
            Face::Back => "B",
        };
        match self.kind {
            MoveKind::Face(face) => f.write_str(face_symbol(face))?,
            MoveKind::Wide(face) => write!(f, "{}w", face_symbol(face))?,
            MoveKind::Slice(axis) => f.write_str(match axis {
                Axis::X => "M",
                Axis::Y => "E",
                Axis::Z => "S",
            })?,
            MoveKind::Rotation(axis) => f.write_str(match axis {
                Axis::X => "x",
                Axis::Y => "y",
                Axis::Z => "z",
            })?,
        }
        f.write_str(match self.amount {
            Amount::Clockwise => "",
            Amount::Prime => "'",
            Amount::Half => "2",
        })
    }
}
