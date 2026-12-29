#![forbid(unsafe_code)]

mod contrast;
mod layout;
mod motion;
mod theme;

pub use contrast::{Rgb, contrast_ratio};
pub use layout::{Breakpoint, COMPACT_MAX_WIDTH, MIN_TOUCH_TARGET, Spacing, breakpoint_for};
pub use motion::{Motion, MotionPreference};
pub use theme::{Palette, Theme, ThemeKind};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp
)]
mod tests;
