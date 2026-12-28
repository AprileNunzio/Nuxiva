#![deny(unsafe_code)]

mod controller;
mod keystore;
mod layout;
mod locale;
mod runtime;

pub use controller::{ChatLine, Controller, ProjectLine};
#[cfg(not(windows))]
pub use keystore::DevProtector;
#[cfg(windows)]
pub use keystore::DpapiProtector;
pub use keystore::{KeyProtector, KeyStore};
pub use layout::{Layout, layout_for};
pub use locale::{LOCALES, pick_locale};
pub use runtime::{data_dir, open_controller};

#[allow(
    unsafe_code,
    clippy::all,
    clippy::pedantic,
    clippy::restriction,
    missing_debug_implementations
)]
mod ui {
    slint::include_modules!();
}

pub use ui::{AppWindow, ErrorText, MessageRow, ProjectRow};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
