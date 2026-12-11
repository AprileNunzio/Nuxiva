#![forbid(unsafe_code)]

mod adapt;
mod count;
mod error;
mod plan;
mod platform;

pub use adapt::{MAX_TEXT, MAX_THREAD, Variant, adapt, hashtag, hashtags};
pub use count::{graphemes, is_url, weighted};
pub use error::{SocialError, SocialResult};
pub use plan::{Cadence, Entry, MAX_ENTRIES, PlanRequest, plan};
pub use platform::{ALL, Platform};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
