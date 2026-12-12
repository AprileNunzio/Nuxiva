#![forbid(unsafe_code)]

pub mod advice;
pub mod capability;
pub mod codec;
pub mod error;
pub mod event;
pub mod report;
pub mod request;
pub mod stream;

#[cfg(test)]
mod tests;

pub use advice::{Advice, Topic, advise};
pub use capability::{Capabilities, Capability};
pub use codec::Codec;
pub use error::{CamError, CamResult};
pub use event::{Stage, StageEvent};
pub use report::{DeviceInfo, Discovery, Method, Warning};
pub use request::{AccessRequest, MAX_FIELD};
pub use stream::{StreamProfile, StreamRole};
