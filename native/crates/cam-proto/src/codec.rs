use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Codec {
    H264,
    H265,
    Mjpeg,
    Mpeg4,
    Unknown,
}

impl Codec {
    #[must_use]
    pub fn parse(name: &str) -> Self {
        let lower = name.trim().to_ascii_lowercase();
        match lower.as_str() {
            "h264" | "h.264" | "avc" | "x264" => Self::H264,
            "h265" | "h.265" | "hevc" | "x265" => Self::H265,
            "jpeg" | "mjpeg" | "mjpg" | "motion-jpeg" | "jpg" => Self::Mjpeg,
            "mpeg4" | "mpeg4-generic" | "mp4v-es" => Self::Mpeg4,
            _ => Self::Unknown,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::H264 => "h264",
            Self::H265 => "h265",
            Self::Mjpeg => "mjpeg",
            Self::Mpeg4 => "mpeg4",
            Self::Unknown => "unknown",
        }
    }

    #[must_use]
    pub const fn passthrough(self) -> bool {
        matches!(self, Self::H264 | Self::H265)
    }
}
