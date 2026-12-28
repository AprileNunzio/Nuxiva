#![forbid(unsafe_code)]

mod agent;
mod model;
mod orchestrator;
mod plan;
mod prompt;

pub use agent::{AgentDef, Budget, RunResult, Stop, ToolRunner, run_agent};
pub use model::{Decision, FakeModel, ModelClient, ToolCall};
pub use orchestrator::{Oracle, StepReport, execute_plan};
pub use plan::{MAX_STEPS, Plan, Step};
pub use prompt::{MAX_OBSERVATION, Prompt, Segment, Trust};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
