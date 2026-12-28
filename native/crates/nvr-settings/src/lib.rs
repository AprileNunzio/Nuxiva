#![forbid(unsafe_code)]

pub mod error;
pub mod migrate;
pub mod model;
pub mod seal;
pub mod validate;

#[cfg(test)]
mod tests;

pub use error::{SettingsError, SettingsResult};
pub use migrate::{CURRENT_VERSION, load};
pub use model::{Integration, Locks, NvrSettings, Retention, Roots, Telegram};
pub use seal::{open, seal};
