#![forbid(unsafe_code)]

mod error;
mod id;
mod label;
mod message;
mod ports;
mod project;

#[cfg(feature = "testing")]
pub mod testing;

pub use error::{ErrorKind, SolarError, SolarResult};
pub use id::{ConversationId, JobId, MessageId, PlanId, ProjectId};
pub use label::{Label, MAX_LABEL_CHARS};
pub use message::{MAX_TEXT_BYTES, Message, MessageText, Role};
pub use ports::{Clock, Entropy};
pub use project::{ExecMode, Project};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
