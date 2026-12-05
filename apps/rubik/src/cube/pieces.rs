use super::moves::Axis;

pub(crate) type Position = [i8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
    Right,
    Left,
    Up,
    Down,
    Front,
    Back,
}

impl Face {
    pub(crate) const ALL: [Self; 6] = [
        Self::Right,
        Self::Left,
        Self::Up,
        Self::Down,
        Self::Front,
        Self::Back,
    ];

    pub(crate) fn axis(self) -> Axis {
        match self {
            Self::Right | Self::Left => Axis::X,
            Self::Up | Self::Down => Axis::Y,
            Self::Front | Self::Back => Axis::Z,
        }
    }

    pub(crate) fn side(self) -> i8 {
        match self {
            Self::Right | Self::Up | Self::Front => 1,
            Self::Left | Self::Down | Self::Back => -1,
        }
    }

    pub(crate) fn normal(self) -> Position {
        let mut normal = [0; 3];
        normal[self.axis() as usize] = self.side();
        normal
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sticker {
    Red,
    Orange,
    White,
    Yellow,
    Green,
    Blue,
}

impl Sticker {
    pub(crate) const ALL: [Self; 6] = [
        Self::White,
        Self::Yellow,
        Self::Red,
        Self::Orange,
        Self::Green,
        Self::Blue,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Yellow => "Yellow",
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Green => "Green",
            Self::Blue => "Blue",
        }
    }

    fn on_solved_face(face: Face) -> Self {
        match face {
            Face::Right => Self::Red,
            Face::Left => Self::Orange,
            Face::Up => Self::White,
            Face::Down => Self::Yellow,
            Face::Front => Self::Green,
            Face::Back => Self::Blue,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cubie {
    pub(crate) position: Position,
    stickers: [Option<Sticker>; 6],
}

impl Cubie {
    pub(super) fn solved(position: Position) -> Self {
        Self {
            position,
            stickers: Face::ALL.map(|face| {
                (position[face.axis() as usize] == face.side())
                    .then(|| Sticker::on_solved_face(face))
            }),
        }
    }

    pub(crate) fn sticker(self, face: Face) -> Option<Sticker> {
        self.stickers[face as usize]
    }

    pub(super) fn rotate(&mut self, axis: Axis, quarters: i8) {
        self.position = axis.rotate(self.position, quarters);
        let stickers = self.stickers;
        self.stickers = Face::ALL.map(|face| {
            let normal = axis.rotate(face.normal(), -quarters);
            let original = Face::ALL
                .into_iter()
                .find(|candidate| candidate.normal() == normal)
                .unwrap();
            stickers[original as usize]
        });
    }
}
