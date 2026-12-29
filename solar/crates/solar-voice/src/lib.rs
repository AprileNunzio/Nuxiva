#![forbid(unsafe_code)]

mod intent;
mod policy;
mod session;

pub use intent::{Intent, Language, MAX_TRANSCRIPT_CHARS, parse_intent, sanitize_transcript};
pub use policy::AudioPolicy;
pub use session::{Phase, VoiceSession};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
