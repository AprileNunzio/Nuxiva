#![forbid(unsafe_code)]

mod cache;
mod catalog;
mod config;
mod engine;
mod error;
mod journal;
mod ledger;
mod mission;
mod mode;
mod prompt;
mod replan;

pub use cache::{PlanCache, shape_key};
pub use catalog::{MAX_QUERY_BYTES, line, query, render, retrieve};
pub use config::{Config, DAY_MS, Gate, MAX_CONFIG_BYTES};
pub use engine::{Checked, Engine, Prepared, Verdict, plan_hash};
pub use error::{EngineError, EngineResult};
pub use journal::{MAX_JOURNAL_BYTES, SealedJournal};
pub use ledger::{Bucket, GateStatus, KEEP_DAYS, Ledger, MAX_LEDGER_BYTES, Sample};
pub use mission::{admit as mission_admit, judge as mission_judge};
pub use mode::{Mode, Switch};
pub use prompt::{PLAN_SCHEMA, PLAN_SYSTEM, PlanRequest, build, goal_shape};
pub use replan::{Replan, decide as replan_decide, kind_key};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_mission;
#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_replan;
