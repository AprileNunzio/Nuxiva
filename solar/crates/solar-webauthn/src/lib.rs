#![forbid(unsafe_code)]

mod authdata;
mod b64;
mod client;
mod credential;
mod login;
mod pending;
mod register;
mod service;

pub use credential::{Credential, StoredCredential};
pub use service::{RelyingParty, WebAuthn};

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
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod fuzz_tests;
