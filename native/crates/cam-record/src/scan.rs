use std::fs;
use std::path::Path;

use nuxiva_nvr_core::{Segment, Tier, valid_id};

use crate::error::RecordError;
use crate::stamp;

const MAX_FILES: usize = 200_000;

pub fn camera_segments(
    root: &Path,
    camera: &str,
    segment_s: u32,
    audio: bool,
    now_ms: u64,
) -> Result<Vec<Segment>, RecordError> {
    if !valid_id(camera) {
        return Err(RecordError::Camera);
    }
    let dir = root.join(camera);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(RecordError::Io),
    };
    let duration_ms = u64::from(segment_s).saturating_mul(1000);
    let mut out = Vec::new();
    for entry in entries.take(MAX_FILES).filter_map(Result::ok) {
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(stem) = name
            .strip_suffix(".mp4")
            .or_else(|| name.strip_suffix(".nvx"))
        else {
            continue;
        };
        let Some(start_ms) = stamp::parse(stem) else {
            continue;
        };
        if start_ms.saturating_add(duration_ms) > now_ms {
            continue;
        }
        out.push(Segment {
            id: stem.to_owned(),
            camera: camera.to_owned(),
            start_ms,
            duration_ms: u32::try_from(duration_ms).unwrap_or(u32::MAX),
            bytes: meta.len(),
            tier: Tier::Continuous,
            audio,
            video: true,
        });
    }
    out.sort_by_key(|s| s.start_ms);
    Ok(out)
}
