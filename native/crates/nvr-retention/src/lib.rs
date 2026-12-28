#![forbid(unsafe_code)]

pub mod rules;
pub mod tiering;

#[cfg(test)]
mod tests;

pub use rules::{EventRef, LabelRule, expired_events};
pub use tiering::{TierPlan, TierPolicy, plan_tiers};
