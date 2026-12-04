#![forbid(unsafe_code)]

mod check;
mod error;
mod pins;
mod redact;
mod seal;
mod vault;

pub use error::{RemoteError, RemoteResult};
pub use pins::{PinBook, Verdict, normalize, ssh_fingerprint, tls_fingerprint};
pub use redact::redact;
pub use seal::{KEY_LEN, Sealed, Sealer};
pub use vault::{Kind, Lease, MAX_ENTRIES, Request, Status, Vault, View};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
