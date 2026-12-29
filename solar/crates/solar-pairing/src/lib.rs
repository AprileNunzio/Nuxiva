#![forbid(unsafe_code)]

mod cert;
mod channel;
mod pake;
mod replay;
mod revocation;
mod rng;
mod update;

pub use cert::{MAX_VALIDITY_MS, NodeCertificate, RenewalRequest, renewal_proof};
pub use channel::{Channel, Sealed};
pub use pake::{
    MAX_ATTEMPTS, PairingCode, PairingWindow, PakeState, Role, SessionKey, WINDOW_MS, start,
};
pub use replay::{ReplayGuard, ReplayTable};
pub use revocation::{RevocationList, RevocationStore};
pub use update::SignedUpdate;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
