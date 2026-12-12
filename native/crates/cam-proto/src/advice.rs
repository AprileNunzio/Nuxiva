use serde::{Deserialize, Serialize};

use crate::codec::Codec;
use crate::stream::{StreamProfile, StreamRole};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Bitrate,
    Fps,
    Resolution,
    Codec,
    SubMissing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advice {
    pub stream: String,
    pub topic: Topic,
    pub current: u32,
    pub wanted: u32,
}

const MAX_MAIN_FPS: u32 = 25;
const MAX_SUB_FPS: u32 = 15;
const MAX_SUB_WIDTH: u32 = 800;
const MAX_SUB_BITRATE: u32 = 768;

const fn main_bitrate(pixels: u64, codec: Codec) -> u32 {
    let base = if pixels <= 1_000_000 {
        1024
    } else if pixels <= 2_100_000 {
        2048
    } else if pixels <= 4_200_000 {
        4096
    } else {
        6144
    };
    match codec {
        Codec::H265 => base / 2,
        _ => base,
    }
}

fn main_advice(s: &StreamProfile, out: &mut Vec<Advice>) {
    let wanted = main_bitrate(s.pixels(), s.codec);
    if s.bitrate_kbps > wanted.saturating_mul(2) {
        out.push(Advice {
            stream: s.token.clone(),
            topic: Topic::Bitrate,
            current: s.bitrate_kbps,
            wanted,
        });
    }
    if s.fps > MAX_MAIN_FPS {
        out.push(Advice {
            stream: s.token.clone(),
            topic: Topic::Fps,
            current: s.fps,
            wanted: MAX_MAIN_FPS,
        });
    }
    if matches!(s.codec, Codec::Mjpeg | Codec::Mpeg4) {
        out.push(Advice {
            stream: s.token.clone(),
            topic: Topic::Codec,
            current: 0,
            wanted: 0,
        });
    }
}

fn sub_advice(s: &StreamProfile, out: &mut Vec<Advice>) {
    if s.width > MAX_SUB_WIDTH {
        out.push(Advice {
            stream: s.token.clone(),
            topic: Topic::Resolution,
            current: s.width,
            wanted: MAX_SUB_WIDTH,
        });
    }
    if s.fps > MAX_SUB_FPS {
        out.push(Advice {
            stream: s.token.clone(),
            topic: Topic::Fps,
            current: s.fps,
            wanted: MAX_SUB_FPS,
        });
    }
    if s.bitrate_kbps > MAX_SUB_BITRATE {
        out.push(Advice {
            stream: s.token.clone(),
            topic: Topic::Bitrate,
            current: s.bitrate_kbps,
            wanted: MAX_SUB_BITRATE,
        });
    }
}

#[must_use]
pub fn advise(streams: &[StreamProfile]) -> Vec<Advice> {
    let mut out = Vec::new();
    for s in streams {
        match s.role {
            StreamRole::Main => main_advice(s, &mut out),
            StreamRole::Sub => sub_advice(s, &mut out),
            _ => {}
        }
    }
    if let Some(main) = streams.iter().find(|s| s.role == StreamRole::Main) {
        if !streams.iter().any(|s| s.role == StreamRole::Sub) && main.pixels() > 2_100_000 {
            out.push(Advice {
                stream: main.token.clone(),
                topic: Topic::SubMissing,
                current: 0,
                wanted: 0,
            });
        }
    }
    out
}
