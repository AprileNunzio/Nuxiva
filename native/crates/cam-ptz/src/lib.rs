#![forbid(unsafe_code)]

pub mod command;
pub mod presets;
pub mod run;
pub mod soap;

#[cfg(test)]
mod tests;

pub use command::Command;
pub use presets::Preset;
pub use run::{Outcome, execute};
