#![forbid(unsafe_code)]

mod child;
mod confirm;
mod policy;
mod voice;

pub use child::{
    Actor, ChildDenial, ChildProfile, MAX_SUMMARY_DAYS, MAX_TRANSCRIPT_DAYS, promote_to_adult,
};
pub use confirm::{Confirm, Evidence, SENSITIVE_ACTIONS, is_sensitive, satisfied, sensitive_floor};
pub use policy::{Denial, Permission, PolicySet, Request, Role, RoleKind};
pub use voice::{Identity, Lockout, VoiceMatch, VoiceThresholds, VoiceTrust, identify};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
