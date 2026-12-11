use serde::{Deserialize, Serialize};

use crate::error::{LinkResult, check};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaPreset {
    Mp4H264,
    WebmVp9,
    Gif,
    Mp3,
    Wav,
    Thumbnail,
}

pub const MEDIA_INPUTS: [&str; 16] = [
    "mp4", "mov", "mkv", "webm", "avi", "m4v", "wav", "mp3", "ogg", "flac", "m4a", "aac", "opus",
    "png", "jpg", "jpeg",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub preset: MediaPreset,
    #[serde(default)]
    pub start_seconds: Option<f64>,
    #[serde(default)]
    pub duration_seconds: Option<f64>,
    #[serde(default)]
    pub width: Option<u32>,
}

impl MediaPreset {
    #[must_use]
    pub const fn outputs(self) -> &'static [&'static str] {
        match self {
            Self::Mp4H264 => &["mp4"],
            Self::WebmVp9 => &["webm"],
            Self::Gif => &["gif"],
            Self::Mp3 => &["mp3"],
            Self::Wav => &["wav"],
            Self::Thumbnail => &["png", "jpg"],
        }
    }

    const fn audio_only(self) -> bool {
        matches!(self, Self::Mp3 | Self::Wav)
    }
}

fn seconds(value: Option<f64>) -> bool {
    value.is_none_or(|v| v.is_finite() && (0.0..=86_400.0).contains(&v))
}

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

impl Clip {
    pub fn validate(&self) -> LinkResult<()> {
        check(seconds(self.start_seconds), "media.start")?;
        check(
            seconds(self.duration_seconds) && self.duration_seconds.is_none_or(|d| d > 0.0),
            "media.duration",
        )?;
        check(
            self.width
                .is_none_or(|w| (16..=7680).contains(&w) && w % 2 == 0),
            "media.width",
        )?;
        check(
            self.width.is_none() || !self.preset.audio_only(),
            "media.width",
        )
    }

    #[must_use]
    pub fn args(&self, input: &str, output: &str) -> Vec<String> {
        let mut args = owned(&["-hide_banner", "-nostdin", "-loglevel", "error", "-n"]);
        if let Some(start) = self.start_seconds {
            args.extend(["-ss".to_owned(), format!("{start:.3}")]);
        }
        args.extend(owned(&["-protocol_whitelist", "file", "-i"]));
        args.push(format!("file:{input}"));
        if let Some(duration) = self.duration_seconds {
            args.extend(["-t".to_owned(), format!("{duration:.3}")]);
        }
        let scale = self.width.map(|w| format!("scale={w}:-2:flags=lanczos"));
        match self.preset {
            MediaPreset::Mp4H264 => {
                if let Some(scale) = scale {
                    args.extend(["-vf".to_owned(), scale]);
                }
                args.extend(owned(&[
                    "-c:v",
                    "libx264",
                    "-preset",
                    "medium",
                    "-crf",
                    "20",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "aac",
                    "-b:a",
                    "160k",
                    "-movflags",
                    "+faststart",
                ]));
            }
            MediaPreset::WebmVp9 => {
                if let Some(scale) = scale {
                    args.extend(["-vf".to_owned(), scale]);
                }
                args.extend(owned(&[
                    "-c:v",
                    "libvpx-vp9",
                    "-crf",
                    "32",
                    "-b:v",
                    "0",
                    "-c:a",
                    "libopus",
                ]));
            }
            MediaPreset::Gif => {
                let width = self.width.unwrap_or(480);
                args.extend([
                    "-filter_complex".to_owned(),
                    format!("fps=12,scale={width}:-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"),
                ]);
            }
            MediaPreset::Mp3 => args.extend(owned(&["-vn", "-c:a", "libmp3lame", "-q:a", "2"])),
            MediaPreset::Wav => args.extend(owned(&["-vn", "-c:a", "pcm_s16le"])),
            MediaPreset::Thumbnail => {
                if let Some(scale) = scale {
                    args.extend(["-vf".to_owned(), scale]);
                }
                args.extend(owned(&["-frames:v", "1", "-update", "1"]));
            }
        }
        args.push(format!("file:{output}"));
        args
    }
}
