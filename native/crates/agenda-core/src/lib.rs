#![forbid(unsafe_code)]

mod agenda;
mod error;
mod ics;
mod invite;
mod rrule;
mod time;

pub use agenda::{Conflict, Hours, Instance, MAX_INSTANCES, Slot, conflicts, expand, free};
pub use error::{AgendaError, AgendaResult};
pub use ics::{Event, MAX_EVENTS, parse, parse_duration, parse_stamp, unescape};
pub use invite::{Invite, escape, fold, render};
pub use rrule::{Freq, Rule, occurrences};
pub use time::{DAY, Minute, civil_from_days, days_from_civil, days_in_month, weekday};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
