#![forbid(unsafe_code)]

mod deck;
mod error;
mod fsrs;
mod grade;

pub use deck::{Card, Deck, MAX_CARDS, MAX_FIELD, MAX_TOPIC, NewCard, Review, TopicProgress};
pub use error::{TutorError, TutorResult};
pub use fsrs::{DEFAULT_W, Fsrs, MAX_INTERVAL_DAYS, Memory, Rating, interval, retrievability};
pub use grade::{MAX_ANSWER, Verdict, distance, grade, normalize};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp
)]
mod tests;
