#![forbid(unsafe_code)]

mod board;
mod defaults;
mod phase;
mod widget;

pub use board::{Board, GRID_COLS, GRID_ROWS};
pub use defaults::default_board;
pub use phase::{Phase, phase_at};
pub use widget::{Kind, Placement, Widget};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
