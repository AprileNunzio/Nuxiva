#![forbid(unsafe_code)]

mod drawing;
mod error;
mod plan;
mod run;
mod script;

pub use drawing::{Drawing, Entity, Layer, MAX_ENTITIES, MAX_LAYERS, MAX_TEXT, Point};
pub use error::{CadError, CadResult};
pub use plan::{Budget, CadPlan, SCRIPT_NAME, SEED_NAME, argv};
pub use run::execute;
pub use script::render;

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod tests;
