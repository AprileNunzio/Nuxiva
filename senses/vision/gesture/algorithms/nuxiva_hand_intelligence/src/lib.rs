#![forbid(unsafe_code)]

pub mod algo_router;
pub mod fingers;
pub mod movement_learner;

pub use algo_router::{
    AlgorithmFeedback, AlgorithmMetrics, HandAlgoRouter, HandTaskContext, RoutingDecision,
};
pub use fingers::{Finger, FingerState, HandKinematics, analyze_hand};
pub use movement_learner::{
    DemonstrationExport, MovementLearner, MovementMatch, MovementPrototype,
};

#[cfg(test)]
mod tests;
