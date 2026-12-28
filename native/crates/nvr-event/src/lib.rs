#![forbid(unsafe_code)]

pub mod builder;

#[cfg(test)]
mod tests;

pub use builder::{Event, EventBuilder, EventConfig, Notice, NoticeKind};
