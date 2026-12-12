#![forbid(unsafe_code)]
#![allow(
    clippy::must_use_candidate,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::missing_panics_doc
)]

pub mod auth;
pub mod config;
pub mod http;
pub mod net;
pub mod rtsp;
pub mod xml;

pub use config::{AuthMode, SimConfig, SimProfile};
pub use net::Sim;
