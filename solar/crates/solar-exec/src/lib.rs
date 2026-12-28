#![forbid(unsafe_code)]

mod backend;
mod plan;
mod process;
mod toolchain;

pub use backend::{ExecBackend, FakeBackend, Level, Limits, Outcome, Spec};
pub use plan::{MAX_ARGS, plan_install, plan_script, plan_shell};
pub use process::{ProcessBackend, pump};
pub use toolchain::Toolchains;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
