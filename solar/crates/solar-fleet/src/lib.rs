#![forbid(unsafe_code)]

mod bridge;
mod dispatch;
mod workflow;

pub use bridge::{BridgeKind, EditStage, SafeEdit};
pub use dispatch::{Dispatcher, Target};
pub use workflow::{Step, StepId, Workflow, WorkflowRun};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
