#![forbid(unsafe_code)]

mod admin;
mod assets;
mod bind;
mod csrf;
mod dir_assets;
mod ext;
mod headers;
mod http;
mod limiter;
mod server;

pub use admin::{AdminAuth, AdminConsole, NodeSource};
pub use assets::{Asset, AssetSource, BytesAsset, WidgetSource};
pub use bind::{BindPolicy, DEFAULT_PORT, is_private_ip};
pub use csrf::CsrfGuard;
pub use dir_assets::{DirAssets, MAX_ASSET_BYTES};
pub use ext::{ApiExtension, ApiReply};
pub use headers::{SECURITY_HEADERS, origin_allowed};
pub use http::{
    MAX_BODY_BYTES, MAX_HEAD_BYTES, Request, parse_request, render, render_bytes, render_typed,
};
pub use limiter::AttemptLimiter;
pub use server::{Console, Handler, serve_one, serve_stream, set_timeouts};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod fuzz_tests;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod dir_tests;
