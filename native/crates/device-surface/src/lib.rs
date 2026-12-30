#![forbid(unsafe_code)]

pub mod codec;
pub mod error;
pub mod model;
pub mod resolve;

pub use codec::resolve_coded;
pub use error::SurfaceError;
pub use model::{Grants, Input, Listening, Overlay, Platform};
pub use resolve::{Surface, declaration, resolve, scopes};

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod tests;
