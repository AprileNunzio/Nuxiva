#![forbid(unsafe_code)]

pub mod hls;
pub mod limits;
pub mod quality;

#[cfg(test)]
mod tests;

pub use hls::{HlsError, PlaylistEntry, playlist};
pub use limits::{LimitError, ViewerLimiter};
pub use quality::{Quality, TileRequest, choose};
