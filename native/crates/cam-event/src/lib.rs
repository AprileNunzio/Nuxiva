#![forbid(unsafe_code)]

pub mod error;
pub mod event;
pub mod kind;
pub mod validate;

#[cfg(test)]
mod tests;

pub use error::EventError;
pub use event::{BBox, SceneEvent, Source};
pub use kind::Kind;
