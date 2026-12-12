use serde::{Deserialize, Serialize};

use crate::codec::Codec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamRole {
    Main,
    Sub,
    Third,
    Snapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamProfile {
    pub token: String,
    pub name: String,
    pub role: StreamRole,
    pub uri: String,
    pub codec: Codec,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub audio: bool,
    pub verified: bool,
}

impl StreamProfile {
    #[must_use]
    pub const fn pixels(&self) -> u64 {
        (self.width as u64).saturating_mul(self.height as u64)
    }
}

pub fn assign_roles(streams: &mut [StreamProfile]) {
    streams.sort_by(|a, b| {
        b.pixels()
            .cmp(&a.pixels())
            .then_with(|| b.bitrate_kbps.cmp(&a.bitrate_kbps))
            .then_with(|| a.token.cmp(&b.token))
    });
    for (index, stream) in streams.iter_mut().enumerate() {
        if stream.role == StreamRole::Snapshot {
            continue;
        }
        stream.role = match index {
            0 => StreamRole::Main,
            1 => StreamRole::Sub,
            _ => StreamRole::Third,
        };
    }
}
