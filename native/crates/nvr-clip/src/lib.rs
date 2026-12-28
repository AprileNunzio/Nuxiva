#![forbid(unsafe_code)]

pub mod plan;

#[cfg(test)]
mod tests;

pub use plan::{ClipError, ClipPlan, ClipRequest, plan_clip};
