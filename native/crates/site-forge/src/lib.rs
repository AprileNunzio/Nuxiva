#![forbid(unsafe_code)]

mod error;
pub mod escape;
mod output;
mod render;
mod spec;
mod style;

pub use error::{ForgeError, ForgeResult};
pub use output::{Built, MAX_SITE_BYTES, build, safe_dir, write};
pub use render::CSP;
pub use spec::{
    Action, Block, Item, MAX_BLOCKS, MAX_ITEMS, MAX_PAGES, Mode, Page, Picture, Plan, Site, Theme,
};
pub use style::{css, ink, luminance};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
