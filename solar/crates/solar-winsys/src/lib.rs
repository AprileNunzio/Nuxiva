#![cfg_attr(not(windows), forbid(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_code))]

#[cfg(windows)]
mod acl;
#[cfg(windows)]
mod backend;
#[cfg(windows)]
mod container;
#[cfg(windows)]
mod dpapi;
#[cfg(windows)]
mod handles;
#[cfg(windows)]
mod job;
#[cfg(windows)]
mod locale;
#[cfg(windows)]
mod spawn;
#[cfg(windows)]
mod wide;

#[cfg(windows)]
pub use backend::AppContainerBackend;
#[cfg(windows)]
pub use dpapi::{protect, unprotect};
#[cfg(windows)]
pub use locale::user_locale;

pub const SUPPORTED: bool = cfg!(windows);

#[cfg(all(test, windows))]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
