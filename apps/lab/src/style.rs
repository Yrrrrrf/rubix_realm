//! The lab's palette: brass instruments on cyanotype blue. Colors are `0xRRGGBB`.

/// The canvas and the window frame around it.
pub const INK: u32 = 0x0c1826;
/// Side panels.
pub const DECK: u32 = 0x12233a;
/// Hovered and selected rows on a panel.
pub const DECK_RAISED: u32 = 0x1a2f4b;
/// Hairlines, borders, switch tracks.
pub const RULE: u32 = 0x223a56;
pub const PAPER: u32 = 0xe4ecf3;
pub const FADED: u32 = 0x8299b0;
/// The one accent: what is active, running, or switched on.
pub const BRASS: u32 = 0xd8a548;
pub const BRASS_HOVER: u32 = 0xe6b862;

/// Equations only. Math is set in serif italic, by convention.
pub const MATH_FONT: &str = "DejaVu Serif";

/// Below these logical widths the side panels give way to the canvas.
pub const HIDE_INSPECTOR_BELOW: f32 = 1060.;
pub const COMPACT_RAIL_BELOW: f32 = 820.;
