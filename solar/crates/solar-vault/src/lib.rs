#![forbid(unsafe_code)]

mod key;
mod vault;

pub use key::{Key, KeySource, StaticKeySource};
pub use vault::{OVERHEAD, Vault};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
