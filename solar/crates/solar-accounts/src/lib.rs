#![forbid(unsafe_code)]

mod bootstrap;
mod invite;
mod store;
mod user;

pub use bootstrap::Bootstrap;
pub use invite::INVITE_TTL_MS;
pub use store::Accounts;
pub use user::{PERMISSIONS, Role, User, UserView, app_permission, permission_known};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
