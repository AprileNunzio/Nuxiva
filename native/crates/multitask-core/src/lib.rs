#![forbid(unsafe_code)]

mod config;
mod error;
mod gate;
mod lexicon;
mod plan;
mod schedule;
mod structure;
mod text;

pub use config::{BPS, Config, HARD_MAX_TASKS, MAX_INPUT_BYTES, MAX_TASK_BYTES};
pub use error::{SplitError, SplitResult};
pub use gate::{Assessment, Reason, assess};
pub use lexicon::{
    Evidence, KEY_BYTES, Keyed, Language, Lexicon, MAX_LANGS, MAX_STATE_BYTES, language,
};
pub use plan::{Kind, Plan, Proposal, Proposed, Task, enumerated, validate};
pub use schedule::{Wave, waves};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
