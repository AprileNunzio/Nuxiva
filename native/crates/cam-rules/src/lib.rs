#![forbid(unsafe_code)]

pub mod action;
pub mod context;
pub mod engine;
pub mod error;
pub mod rule;
pub mod template;

#[cfg(test)]
mod tests;

pub use action::Action;
pub use context::{ArmMode, Context, Occupancy};
pub use engine::{Fired, State, evaluate};
pub use error::RuleError;
pub use rule::{Rule, Window};
