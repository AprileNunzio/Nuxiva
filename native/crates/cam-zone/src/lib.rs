#![forbid(unsafe_code)]

pub mod geometry;
pub mod line;
pub mod mask;
pub mod polygon;
pub mod tamper;

#[cfg(test)]
mod tests;

pub use geometry::{Point, Rect, unit};
pub use line::{Direction, Line};
pub use mask::{mask_filter, valid_masks};
pub use polygon::{Mode, Polygon};
pub use tamper::{FrameStats, Tamper, detect};
