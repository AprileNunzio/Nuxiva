#![forbid(unsafe_code)]

pub mod backoff;
pub mod command;
pub mod config;
pub mod daemon;
pub mod error;
pub mod events;
pub mod mark;
pub mod reaper;
pub mod scan;
pub mod seal;
pub mod stamp;
pub mod status;
pub mod worker;

#[cfg(test)]
mod tests;

pub use backoff::Backoff;
pub use command::RecordSpec;
pub use error::RecordError;
