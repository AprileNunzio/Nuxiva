#![forbid(unsafe_code)]

mod check;
mod extract;
mod normal;

pub use check::{
    CLOSE_BPS, Citation, MAX_ANSWER_BYTES, MAX_CITATIONS, MAX_SOURCE_BYTES, MAX_SOURCES, Report,
    Verdict, check,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
