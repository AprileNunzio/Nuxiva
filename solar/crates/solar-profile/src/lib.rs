#![forbid(unsafe_code)]

mod model;

pub use model::{
    Corner, Language, MAX_PROFILE_BYTES, Profile, TaskbarEdge, Theme, WindowMode, WindowState,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
