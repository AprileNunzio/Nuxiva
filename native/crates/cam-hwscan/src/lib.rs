#![forbid(unsafe_code)]

pub mod inventory;
pub mod parse;
pub mod plan;
pub mod probe;

#[cfg(test)]
mod tests;

pub use inventory::{Disk, Gpu, GpuKind, Inventory};
pub use plan::{AiClass, Decoder, Plan, plan};
