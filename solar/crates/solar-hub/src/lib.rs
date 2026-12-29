#![forbid(unsafe_code)]

mod audit;
mod connection;
mod skill;

pub use audit::{AuditEntry, AuditLog};
pub use connection::{Connection, Hub, Level, ToolCall, Verdict};
pub use skill::{SkillPackage, TrustRoot};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
