use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use nuxiva_nvr_core::valid_id;
use nuxiva_vault_media::NONCE_LEN;
use nuxiva_vault_media::v2::{SegmentSpec, open_segment, seal_segment};
use zeroize::Zeroizing;

use crate::error::RecordError;
use crate::stamp;

const MIN_KEY: usize = 32;
const MAX_KEY: usize = 4096;
const MAX_SEGMENT: u64 = 512 * 1024 * 1024;
const SETTLE_MS: u64 = 5_000;

pub fn load_key(path: &Path) -> Result<Zeroizing<Vec<u8>>, RecordError> {
    let meta = fs::symlink_metadata(path).map_err(|_| RecordError::Key)?;
    if !meta.is_file() || meta.mode() & 0o077 != 0 {
        return Err(RecordError::Key);
    }
    let size = usize::try_from(meta.len()).map_err(|_| RecordError::Key)?;
    if !(MIN_KEY..=MAX_KEY).contains(&size) {
        return Err(RecordError::Key);
    }
    let mut buffer = Zeroizing::new(Vec::with_capacity(size));
    File::open(path)
        .and_then(|mut f| f.read_to_end(&mut buffer))
        .map_err(|_| RecordError::Key)?;
    Ok(buffer)
}

fn day_of(stem: &str) -> Option<String> {
    let date = stem.split_once('-')?.0;
    Some(format!(
        "{}-{}-{}",
        date.get(0..4)?,
        date.get(4..6)?,
        date.get(6..8)?
    ))
}

fn nonce() -> Result<[u8; NONCE_LEN], RecordError> {
    let mut out = [0u8; NONCE_LEN];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut out))
        .map_err(|_| RecordError::Seal)?;
    Ok(out)
}

fn seal_file(
    key: &[u8],
    dir: &Path,
    camera: &str,
    stem: &str,
    segment_s: u32,
    audio: bool,
) -> Result<(), RecordError> {
    let plain_path = dir.join(format!("{stem}.mp4"));
    let meta = fs::symlink_metadata(&plain_path).map_err(|_| RecordError::Io)?;
    if !meta.is_file() || meta.len() > MAX_SEGMENT {
        return Err(RecordError::Path);
    }
    let day = day_of(stem).ok_or(RecordError::Segment)?;
    let start_ms = stamp::parse(stem).ok_or(RecordError::Segment)?;
    let raw = Zeroizing::new(fs::read(&plain_path).map_err(|_| RecordError::Io)?);
    let spec = SegmentSpec {
        segment_id: stem,
        camera_id: camera,
        day: &day,
        recorded_at_ms: start_ms,
        duration_ms: segment_s.saturating_mul(1000),
        has_audio: audio,
        has_video: true,
        tier: "continuous",
    };
    let sealed = seal_segment(key, &spec, &nonce()?, &raw).map_err(|_| RecordError::Seal)?;
    let target = dir.join(format!("{stem}.nvx"));
    let temp = dir.join(format!("{stem}.nvx.tmp"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|_| RecordError::Io)?;
    file.write_all(&sealed)
        .and_then(|()| file.sync_all())
        .map_err(|_| RecordError::Io)?;
    fs::rename(&temp, &target).map_err(|_| RecordError::Io)?;
    fs::remove_file(&plain_path).map_err(|_| RecordError::Io)
}

pub fn seal_camera(
    root: &Path,
    camera: &str,
    key: &[u8],
    segment_s: u32,
    audio: bool,
    now_ms: u64,
) -> Result<usize, RecordError> {
    if !valid_id(camera) {
        return Err(RecordError::Camera);
    }
    let dir = root.join(camera);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(_) => return Err(RecordError::Io),
    };
    let window = u64::from(segment_s)
        .saturating_mul(1000)
        .saturating_add(SETTLE_MS);
    let mut done = 0usize;
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name();
        let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".mp4")) else {
            continue;
        };
        let Some(start_ms) = stamp::parse(stem) else {
            continue;
        };
        if start_ms.saturating_add(window) > now_ms {
            continue;
        }
        if seal_file(key, &dir, camera, stem, segment_s, audio).is_ok() {
            done = done.saturating_add(1);
        }
    }
    Ok(done)
}

pub fn open(root: &Path, key: &[u8], camera: &str, id: &str) -> Result<Vec<u8>, RecordError> {
    if !valid_id(camera) || !valid_id(id) {
        return Err(RecordError::Path);
    }
    let path = root.join(camera).join(format!("{id}.nvx"));
    let meta = fs::symlink_metadata(&path).map_err(|_| RecordError::Io)?;
    if !meta.is_file() || meta.len() > MAX_SEGMENT.saturating_add(MAX_SEGMENT / 4) {
        return Err(RecordError::Path);
    }
    let bytes = fs::read(&path).map_err(|_| RecordError::Io)?;
    let (header, plain) = open_segment(key, &bytes).map_err(|_| RecordError::Seal)?;
    if header.camera_id != camera || header.segment_id != id {
        return Err(RecordError::Seal);
    }
    Ok(plain)
}
