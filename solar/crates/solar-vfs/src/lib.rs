#![forbid(unsafe_code)]

mod acl;
mod path;
mod quota;
mod trash;
mod zone;

pub use acl::{Access, Grant, Principal, decide};
pub use path::{MAX_DEPTH, MAX_PATH_BYTES, MAX_SEGMENT_BYTES, VfsPath};
pub use quota::Quota;
pub use trash::{TrashEntry, expired, trash_target};
pub use zone::Zone;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
