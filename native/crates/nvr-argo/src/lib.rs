#![forbid(unsafe_code)]

pub mod admin;
pub mod daemon;
pub mod error;
pub mod events_out;
pub mod grab;
pub mod keys;
pub mod live;
pub mod model;
pub mod pipeline;
pub mod probe;
pub mod provider;
pub mod publish;
pub mod reader;
pub mod settings_io;
pub mod telegram;

#[cfg(test)]
mod tests;

pub use error::{ArgoError, ArgoResult};
