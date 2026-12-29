#![forbid(unsafe_code)]

mod bind;
mod csrf;
mod headers;
mod http;
mod limiter;
mod server;

pub use bind::{BindPolicy, DEFAULT_PORT, is_private_ip};
pub use csrf::CsrfGuard;
pub use headers::{SECURITY_HEADERS, origin_allowed};
pub use http::{MAX_HEAD_BYTES, Request, parse_request, render};
pub use limiter::AttemptLimiter;
pub use server::{Console, serve_one};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
