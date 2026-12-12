use std::fs;
use std::path::Path;

use nuxiva_nvr_core::valid_id;

use crate::error::RecordError;

pub fn remove(root: &Path, camera: &str, id: &str) -> Result<bool, RecordError> {
    if !valid_id(camera) || !valid_id(id) {
        return Err(RecordError::Path);
    }
    let path = root.join(camera).join(format!("{id}.mp4"));
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(RecordError::Io),
    };
    if !meta.is_file() {
        return Err(RecordError::Path);
    }
    fs::remove_file(&path).map_err(|_| RecordError::Io)?;
    Ok(true)
}

#[must_use]
pub fn apply(root: &Path, victims: &[(String, String)]) -> usize {
    victims
        .iter()
        .filter(|(camera, id)| remove(root, camera, id).unwrap_or(false))
        .count()
}
