use image::{RgbaImage, imageops};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Layout {
    Single,
    Columns,
    Rows,
    Triptych,
    Strips,
    Quad,
    Nine,
    Left,
    Right,
    Top,
    Bottom,
}
use Layout::*;

pub const LAYOUTS: [Layout; 11] = [
    Single, Columns, Rows, Quad, Left, Right, Top, Bottom, Triptych, Strips, Nine,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Layout {
    pub fn rects(self, (w, h): (u32, u32), gap: u32) -> Vec<Rect> {
        // Split the usable length at integer boundaries so adjacent cells share every pixel.
        let gap = gap.min(w.min(h) / 6);
        let span = |length: u32, n: u32, i: u32| {
            let usable = length - gap * (n + 1);
            (
                gap * (i + 1) + usable * i / n,
                usable * (i + 1) / n - usable * i / n,
            )
        };
        let cell = |cols, rows, c, r| {
            let (x, w) = span(w, cols, c);
            let (y, h) = span(h, rows, r);
            Rect { x, y, w, h }
        };
        let (cols, rows) = match self {
            Single => (1, 1),
            Columns => (2, 1),
            Rows => (1, 2),
            Triptych => (3, 1),
            Strips => (1, 3),
            Quad => (2, 2),
            Nine => (3, 3),
            Left => return vec![cell(2, 1, 0, 0), cell(2, 2, 1, 0), cell(2, 2, 1, 1)],
            Right => return vec![cell(2, 2, 0, 0), cell(2, 2, 0, 1), cell(2, 1, 1, 0)],
            Top => return vec![cell(1, 2, 0, 0), cell(2, 2, 0, 1), cell(2, 2, 1, 1)],
            Bottom => return vec![cell(2, 2, 0, 0), cell(2, 2, 1, 0), cell(1, 2, 0, 1)],
        };
        (0..rows * cols)
            .map(|i| cell(cols, rows, i % cols, i / cols))
            .collect()
    }
}

pub struct Source {
    pub full: RgbaImage,
    pub small: Option<RgbaImage>,
}

impl Source {
    pub fn new(full: RgbaImage) -> Arc<Self> {
        let (w, h) = full.dimensions();
        let max = w.max(h);
        let small = (max > 1500)
            .then(|| imageops::thumbnail(&full, (w * 1500 / max).max(1), (h * 1500 / max).max(1)));
        Arc::new(Self { full, small })
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    #[default]
    Natural,
    Mono,
    Sepia,
    Negative,
    Equalize,
    Gaussian,
    Sharpen,
    Emboss,
    Sobel,
    Laplace,
    Median,
    Mean,
    Bilateral,
    Posterize,
    Solarize,
    Log,
    Power,
    Salt,
    Pepper,
    Speckle,
    SaltPepper,
    NormalNoise,
    Rayleigh,
    LaplaceNoise,
    Poisson,
    ExpNoise,
    Exponential,
    SCurve,
}
pub const EFFECTS: [Effect; 28] = {
    use Effect::*;
    [
        Natural,
        Mono,
        Sepia,
        Negative,
        Equalize,
        Gaussian,
        Sharpen,
        Emboss,
        Sobel,
        Laplace,
        Median,
        Mean,
        Bilateral,
        Posterize,
        Solarize,
        Log,
        Power,
        Exponential,
        SCurve,
        Salt,
        Pepper,
        Speckle,
        SaltPepper,
        NormalNoise,
        Rayleigh,
        LaplaceNoise,
        Poisson,
        ExpNoise,
    ]
};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Edit {
    pub tone: [i16; 9],
    pub effect: Effect,
    pub grain: u16,
    pub vignette: u16,
    pub turns: u8,
    pub mirror: bool,
    pub flip: bool,
    pub stretch: bool,
    #[serde(default)]
    pub contain: bool,
    pub zoom: u16,
    pub offset: [f32; 2],
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Slot {
    pub name: String,
    #[serde(skip)]
    pub source: Option<Arc<Source>>,
    pub edit: Edit,
}
impl Slot {
    pub fn new(name: String, image: RgbaImage) -> Self {
        Self {
            name,
            source: Some(Source::new(image)),
            ..Default::default()
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Board {
    pub size: (u32, u32),
    pub layout: Layout,
    pub gap: u32,
    pub background: [u8; 4],
    pub slots: [Slot; 9],
}
impl Default for Board {
    fn default() -> Self {
        Self {
            size: (1600, 1600),
            layout: Single,
            gap: 0,
            background: [0; 4],
            slots: Default::default(),
        }
    }
}
impl Board {
    pub fn rects(&self) -> Vec<Rect> {
        self.layout.rects(self.size, self.gap)
    }
    pub fn empty(&self) -> bool {
        self.slots.iter().all(|s| s.source.is_none())
    }
    pub fn insert(&mut self, index: usize, slots: Vec<Slot>) {
        if self.empty() && self.layout == Single && index == 0 {
            self.layout = match slots.len() {
                1 => Single,
                2 => Columns,
                3 => Right,
                4 => Quad,
                _ => Nine,
            };
            if self.layout == Single
                && self.size == Board::default().size
                && let Some(source) = &slots[0].source
            {
                self.size = source.full.dimensions();
            }
        }
        for (target, slot) in self.slots[index..].iter_mut().zip(slots) {
            *target = slot;
        }
    }
}

#[derive(Clone)]
pub struct State {
    pub board: Board,
    pub selected: usize,
    pub label: String,
    pub revision: u64,
}

pub struct Document {
    pub state: State,
    pub past: Vec<State>,
    pub future: Vec<State>,
    pub name: String,
    pub saved: u64,
    next: u64,
}

impl Document {
    pub fn new(name: String, board: Board) -> Self {
        Self {
            state: State {
                board,
                selected: 0,
                label: "Opened".into(),
                revision: 0,
            },
            past: vec![],
            future: vec![],
            name,
            saved: 0,
            next: 1,
        }
    }
    pub fn begin(&mut self, label: impl Into<String>) {
        if self.past.len() >= 40 {
            self.past.remove(0);
        }
        self.past.push(self.state.clone());
        self.future.clear();
        self.state.label = label.into();
        self.state.revision = self.next;
        self.next += 1;
    }
    pub fn undo(&mut self) {
        if let Some(old) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.state, old));
        }
    }
    pub fn redo(&mut self) {
        if let Some(next) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.state, next));
        }
    }
}
