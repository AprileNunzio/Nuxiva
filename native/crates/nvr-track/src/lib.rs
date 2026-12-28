#![forbid(unsafe_code)]

pub mod tracker;

#[cfg(test)]
mod tests;

pub use tracker::{Change, Track, Tracker, TrackerConfig};
