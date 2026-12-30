#![forbid(unsafe_code)]

pub mod dest;
pub mod link;
pub mod mqtt;
pub mod sign;
pub mod throttle;
pub mod topics;

#[cfg(test)]
mod tests;

pub use dest::{DestError, validate_destination};
pub use mqtt::MqttError;
pub use sign::{Replay, SignError, sign, verify};
pub use throttle::Throttle;
pub use topics::{discovery_payload, event_topic, state_topic};
