#![forbid(unsafe_code)]

mod book;
mod episode;
mod error;

pub use book::{
    Book, COOLDOWN_DAYS, DAILY_RUNS, MAX_BOOK_BYTES, MAX_KEYS, MAX_SHAPES, MIN_MISTAKES, Trigger,
};
pub use episode::{BAD_BPS, Episode, FollowUp, GOOD_BPS, MAX_SHAPE, Provenance, Verdict, judge};
pub use error::{EpisodeError, EpisodeResult};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
