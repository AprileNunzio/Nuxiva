#![deny(unsafe_code)]

mod control;
mod controller;
mod keystore;
mod layout;
mod locale;
mod overview;
mod panels;
mod reply;
mod runtime;
mod theme;

pub use control::wire_control;
pub use controller::{ChatLine, Controller, ProjectLine};
#[cfg(not(windows))]
pub use keystore::DevProtector;
#[cfg(windows)]
pub use keystore::DpapiProtector;
pub use keystore::{KeyProtector, KeyStore};
pub use layout::{Layout, layout_for};
pub use locale::{LOCALES, pick_locale};
pub use overview::show_overview;
pub const PAGE_CONTROL: i32 = 2;
pub use panels::{AuditLine, AuditView, ConsentChoice, ConsentLine, JobLine};
pub use runtime::{data_dir, model_from_env, open_controller, open_workspace};
pub use theme::{apply_theme, to_color};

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

pub use ui::{
    AppWindow, AuditRow, ConsentRow, ControlData, DeviceCell, ErrorText, FleetCell, HubCell,
    JobRow, MemoryCell, MessageRow, OverviewData, ProjectRow, StandbyCell, Tokens,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests_control;
