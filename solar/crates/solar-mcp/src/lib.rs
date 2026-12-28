#![forbid(unsafe_code)]

mod server;
mod tools;

pub use server::{MAX_LINE, McpServer, PROTOCOL_VERSION, serve_lines};
pub use tools::TOOLS;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
