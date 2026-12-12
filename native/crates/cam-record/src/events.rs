use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use nuxiva_nvr_core::valid_id;

const MAX_BYTES: u64 = 1_048_576;
const MAX_TIMES: usize = 20_000;

#[must_use]
pub fn load(path: &Path) -> Vec<(String, u64)> {
    let Ok(meta) = fs::metadata(path) else {
        return Vec::new();
    };
    if meta.len() > MAX_BYTES {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(map) = serde_json::from_str::<BTreeMap<String, Vec<u64>>>(&text) else {
        return Vec::new();
    };
    map.into_iter()
        .filter(|(camera, _)| valid_id(camera))
        .flat_map(|(camera, times)| times.into_iter().map(move |t| (camera.clone(), t)))
        .take(MAX_TIMES)
        .collect()
}
