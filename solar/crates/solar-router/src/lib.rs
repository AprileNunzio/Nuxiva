#![forbid(unsafe_code)]

mod drivers;
mod estimator;
mod levels;
mod measure;
mod models;
mod router;
mod simulator;
mod view;

pub use drivers::{DriverOffer, DriverProposal, ProposalState};
pub use estimator::Estimator;
pub use levels::{Domain, Level, level_for};
pub use measure::{Measure, MeasureKey, MeasurementReport};
pub use models::{ModelChoice, ModelEntry, ModelNeeds, ModelRegistry, SpendLimit};
pub use router::{Candidate, Explanation, Factors, FallbackEvent, Plan, Reject, Router, run_plan};
pub use simulator::{Divergence, LoggedDecision, replay};
pub use view::NodeView;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
