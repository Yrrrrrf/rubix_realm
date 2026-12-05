use super::{Cube, Sticker, Turn, cfop};

pub(crate) struct Practice {
    case_id: &'static str,
    cross_color: Sticker,
    setup: Cube,
}

impl Practice {
    pub(crate) fn new(case_id: &'static str, turns: &[Turn], cross_color: Sticker) -> Self {
        let mut setup = Cube::default();
        if let Some(turn) = cfop::cross_orientation(&setup, cross_color) {
            setup.apply(turn);
        }
        for turn in turns.iter().rev() {
            setup.apply(turn.inverse());
        }
        Self {
            case_id,
            cross_color,
            setup,
        }
    }

    pub(crate) fn matches(&self, case_id: &str, cross_color: Sticker) -> bool {
        self.case_id == case_id && self.cross_color == cross_color
    }

    pub(crate) fn setup(&self) -> Cube {
        self.setup.clone()
    }
}
