#![forbid(unsafe_code)]

pub mod catalog;
pub mod family;

#[cfg(test)]
mod tests;

pub use catalog::Catalog;
pub use family::{Candidate, Family, PathEntry};
