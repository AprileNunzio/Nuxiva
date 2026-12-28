#![forbid(unsafe_code)]

pub mod error;
pub mod journal;
pub mod keyring;

#[cfg(test)]
mod tests;

pub use error::{StoreError, StoreResult};
pub use journal::{Journal, Record};
pub use keyring::KeyRing;
