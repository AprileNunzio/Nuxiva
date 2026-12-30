#![forbid(unsafe_code)]

mod coap;
mod discover;
mod home;
mod media;
mod oscore;
mod rtsp;
mod rtsp_client;
mod ssdp;
mod voice;

pub use coap::{Kind as CoapKind, MAX_MESSAGE as COAP_MAX_MESSAGE, Message as CoapMessage};
pub use discover::{JointLimits, PlannedProbe, calibrate_gain, conservative_limits, plan};
pub use home::{ActuatorGuard, EntityMap, EntityState, Gate, Merge, StateSync};
pub use media::{EventLog, ListeningPolicy, SoundEvent, SoundKind, validate_stream_url};
pub use oscore::{Context as OscoreContext, Protected};
pub use rtsp::{
    Challenge, Media, Response as RtspResponse, interleaved_frame, parse_sdp,
    request as rtsp_request,
};
pub use rtsp_client::{Credentials, StreamInfo, probe_validated};
pub use ssdp::{
    Announcement, ClassRule, classify, parse_announcement, scan as ssdp_scan, search_request,
};
pub use voice::{
    Action, Event, Phase, QuickCommand, Session, latency_within_budget, quick_command,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_net;
