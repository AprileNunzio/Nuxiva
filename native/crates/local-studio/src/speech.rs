use std::path::PathBuf;

use serde::Deserialize;

use crate::error::{StudioError, StudioResult};
use crate::media::Media;
use crate::render::{MAX_JOB_BYTES, Saved, extension, safe_dir, valid_stem, write_one};
use crate::request::{SpeechFormat, SpeechRequest};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpeech {
    kind: String,
    model: String,
    voice: String,
    text: String,
    #[serde(default)]
    format: String,
    out_dir: String,
    stem: String,
}

#[derive(Debug)]
pub struct SpeechJob {
    pub request: SpeechRequest,
    pub out_dir: PathBuf,
    pub stem: String,
}

fn format_of(name: &str) -> StudioResult<SpeechFormat> {
    match name {
        "" | "wav" => Ok(SpeechFormat::Wav),
        "mp3" => Ok(SpeechFormat::Mp3),
        "flac" => Ok(SpeechFormat::Flac),
        _ => Err(StudioError::Invalid("format")),
    }
}

#[must_use]
pub fn is_speech(raw: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(raw)
        .ok()
        .and_then(|v| {
            v.get("kind")
                .and_then(|k| k.as_str().map(|s| s == "speech"))
        })
        .unwrap_or(false)
}

pub fn parse_speech_job(raw: &[u8]) -> StudioResult<SpeechJob> {
    if raw.len() > MAX_JOB_BYTES {
        return Err(StudioError::TooLarge);
    }
    let job: RawSpeech = serde_json::from_slice(raw).map_err(|_| StudioError::Malformed("job"))?;
    if job.kind != "speech" || !valid_stem(&job.stem) {
        return Err(StudioError::Invalid("stem"));
    }
    let request = SpeechRequest {
        model: job.model,
        input: job.text,
        voice: job.voice,
        format: format_of(&job.format)?,
    };
    request.to_json()?;
    Ok(SpeechJob {
        request,
        out_dir: safe_dir(&job.out_dir)?,
        stem: job.stem,
    })
}

pub fn save_speech(job: &SpeechJob, audio: &Media) -> StudioResult<Vec<Saved>> {
    if !audio.kind.is_audio() {
        return Err(StudioError::Malformed("media"));
    }
    let name = format!("{}.{}", job.stem, extension(audio.kind));
    Ok(vec![write_one(&job.out_dir, &name, audio)?])
}
