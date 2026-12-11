#![forbid(unsafe_code)]

mod bundle;
mod contract;
mod error;
mod lexical;
mod registry;
mod search;
mod types;

pub use bundle::{MAX_BUNDLE_DEPTH, MAX_BUNDLE_FILES, bundle_files, read_document};
pub use contract::{
    Contract, MAX_ID_BYTES, MAX_INPUTS, MAX_SUMMARY_BYTES, MAX_SUMMARY_TOKENS, MAX_TAGS, Param,
    token_estimate,
};
pub use error::{RegistryError, RegistryResult};
pub use lexical::{
    Lexicon, MAX_LEXICAL_DOCS, MAX_LEXICAL_ID_BYTES, MAX_LEXICAL_QUERY_BYTES, MAX_LEXICAL_RESULTS,
    MAX_LEXICAL_TEXT_BYTES, words,
};
pub use registry::{
    DOCUMENT_SCHEMA, Document, Hit, MAX_CAPABILITIES, MAX_DOCUMENT_BYTES, Registry,
};
pub use search::tokenize;
pub use types::{Effect, Origin, Role, State, ValueType};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests_bundle;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod lexical_tests;
