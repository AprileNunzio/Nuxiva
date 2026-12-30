#![forbid(unsafe_code)]

pub mod bundle;
pub mod manifest;
pub mod package;

#[cfg(test)]
mod tests;

pub use manifest::{CustodyEntry, Manifest, SegmentHash};
pub use package::{ExportError, Package, build, verify};
