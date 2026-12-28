#![forbid(unsafe_code)]

mod audit;
mod capability;
mod consent;
mod grants;
mod guard;
mod risk;
mod sink;
mod text;

pub use audit::{AuditChain, AuditEntry, GENESIS, Outcome, verify_entries};
pub use capability::{Bridge, Capability, Interpreter, Manager, Shell};
pub use consent::{Answer, ConsentPrompt, ConsentRequest, Scope};
pub use grants::{Grant, GrantBook};
pub use guard::{Actor, Authorization, Context, Guard, Source};
pub use risk::{Risk, effective_risk};
pub use sink::{AuditSink, FileSink, MemorySink, read_file_entries};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
