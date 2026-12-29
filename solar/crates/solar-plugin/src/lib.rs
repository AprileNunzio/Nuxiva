#![forbid(unsafe_code)]

mod conformance;
mod example;
mod host;
mod registry;

pub use conformance::verify_contract;
pub use example::EchoPlugin;
pub use host::{MAX_INPUT_BYTES, MAX_OUTPUT_BYTES, PluginHost};
pub use registry::{PluginRegistry, RegistryPolicy};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
