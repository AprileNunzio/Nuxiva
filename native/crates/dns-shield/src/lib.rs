pub mod blocklist;
pub mod cache;
pub mod config;
pub mod limiter;
pub mod net;
pub mod reply;
pub mod resolver;
pub mod server;
pub mod stats;
pub mod upstream;
pub mod wire;

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]
mod tests;
