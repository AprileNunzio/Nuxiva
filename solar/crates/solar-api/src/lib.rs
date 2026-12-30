#![forbid(unsafe_code)]

mod app;
mod broker;
mod execution;
mod methods;
mod rpc;
mod session;
mod transport;

pub use app::{API_VERSION, Api, ApiConfig};
pub use broker::Broker;
pub use execution::ExecConfig;
pub use rpc::{MAX_FRAME, MAX_JSON_DEPTH};
pub use session::{Actor, Session, SessionScope};
pub use transport::{read_frame, serve_stream, write_frame};

#[cfg(unix)]
pub use transport::serve_unix;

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
    clippy::arithmetic_side_effects
)]
mod tests_exec;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_jobs;
