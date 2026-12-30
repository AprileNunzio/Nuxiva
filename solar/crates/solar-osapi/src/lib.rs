#![forbid(unsafe_code)]

mod chain;
mod directory;
mod reply;
mod routes;
mod storage;

pub use chain::Chain;
pub use directory::{Directory, Identity};
pub use routes::OsApi;
pub use storage::{MemoryProfiles, ProfileStorage};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
