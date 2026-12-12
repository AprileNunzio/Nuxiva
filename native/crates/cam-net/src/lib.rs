#![forbid(unsafe_code)]

pub mod budget;
pub mod cidr;
pub mod guard;
pub mod io;
pub mod redact;

#[cfg(test)]
mod tests;

pub use budget::AuthBudget;
pub use cidr::Cidr;
pub use guard::{Guard, Target};
pub use io::{LIMIT, connect, read_limited};
pub use redact::redact;
