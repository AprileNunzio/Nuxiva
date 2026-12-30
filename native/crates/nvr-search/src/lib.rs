#![forbid(unsafe_code)]

pub mod embed;
pub mod parse;
pub mod run;
pub mod semantic;

#[cfg(test)]
mod tests;

pub use embed::{DIM, embed};
pub use parse::{Query, parse};
pub use run::{Indexed, search};
pub use semantic::cosine_permille;
