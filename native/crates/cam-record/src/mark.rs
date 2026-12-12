use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use nuxiva_nvr_core::valid_id;

#[must_use]
pub fn promote(root: &Path, segments: &[(String, String)]) -> usize {
    segments
        .iter()
        .filter(|(camera, id)| valid_id(camera) && valid_id(id))
        .filter(|(camera, id)| {
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(root.join(camera).join(format!("{id}.ev")))
                .is_ok()
        })
        .count()
}
