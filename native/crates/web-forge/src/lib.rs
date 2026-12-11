#![forbid(unsafe_code)]

mod error;
mod generate;
mod spec;
mod templates;
mod tree;

pub use error::{WebError, WebResult};
pub use generate::{File, MAX_PROJECT_BYTES, generate};
pub use spec::{Project, Stack, name_ok};
pub use tree::{Written, relative_ok, write};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
