#![forbid(unsafe_code)]

mod def;
mod store;
mod value;

pub use def::{Kind, Risk, Scope, SettingDef};
pub use store::{Change, Settings};
pub use value::Value;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
