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
    let names: Vec<String> = entries
        .take(MAX_FILES)
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    let marked: std::collections::BTreeSet<&str> =
        names.iter().filter_map(|n| n.strip_suffix(".ev")).collect();
    let mut out = Vec::new();
    for name in &names {
        let entry = dir.join(name);
        let Ok(meta) = fs::symlink_metadata(&entry) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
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
            tier: if marked.contains(stem) {
                Tier::Event
            } else {
                Tier::Continuous
            },
            audio,
            video: true,
        });
    }
    out.sort_by_key(|s| s.start_ms);
    Ok(out)
}
