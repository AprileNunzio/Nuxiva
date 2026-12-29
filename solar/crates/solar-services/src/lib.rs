#![forbid(unsafe_code)]

mod accounts;
mod app;
mod audit;
mod backup;
mod cookie;
mod form;
mod handoff;
mod http;
mod i18n;
mod keys;
mod links;
mod lockout;
mod metrics;
mod pages;
mod paths;
mod pki;
mod server;
mod sessions;
mod spec;
mod tls;
pub mod update;

pub use accounts::AccountStore;
pub use app::WebApp;
pub use audit::{AuditLog, Chain, Entry as AuditEntry, hex};
pub use backup::{Backups, Proof as BackupProof};
pub use cookie::{clear as clear_cookie, read as read_cookie, set as set_cookie};
pub use handoff::{Handoff, Kind, key_from_hex};
pub use http::{Request, Response, parse_head};
pub use i18n::{Locale, keys as i18n_keys, locales, text};
pub use keys::{ServiceKeys, fresh_master, load_or_create};
pub use links::LinkStore;
pub use paths::data_dir;
pub use pki::{CA_FILE, CERT_FILE, KEY_FILE, init as init_pki};
pub use server::{serve, serve_one};
pub use sessions::SessionStore;
pub use spec::{ServiceId, ServiceSpec, catalog, spec_of, verify_independence};
pub use tls::server_config;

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
mod tests_audit;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_sessions;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_backup;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod tests_security;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_update;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_link;
