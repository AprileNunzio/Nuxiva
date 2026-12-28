use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use solar_domain::{SolarError, SolarResult};

pub const MAX_REL_BYTES: usize = 240;
pub const MAX_DEPTH: usize = 16;
const MAX_PART_BYTES: usize = 96;
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

fn valid_part(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    !part.is_empty()
        && part.len() <= MAX_PART_BYTES
        && part != "."
        && part != ".."
        && !part.ends_with('.')
        && !part.starts_with(' ')
        && !part.ends_with(' ')
        && !RESERVED.contains(&stem.as_str())
        && part
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ' ' | '(' | ')'))
}

pub fn parts(rel: &str) -> SolarResult<Vec<&str>> {
    if rel.len() > MAX_REL_BYTES {
        return Err(SolarError::limit("solar.error.path.too_long"));
    }
    if rel.is_empty() {
        return Ok(Vec::new());
    }
    let list: Vec<&str> = rel.split('/').collect();
    if list.len() > MAX_DEPTH {
        return Err(SolarError::limit("solar.error.path.too_deep"));
    }
    if !list.iter().all(|p| valid_part(p)) {
        return Err(SolarError::denied("solar.error.path.forbidden"));
    }
    Ok(list)
}

#[cfg(windows)]
fn reparse(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn reparse(_: &fs::Metadata) -> bool {
    false
}

pub fn is_link(path: &Path) -> SolarResult<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.file_type().is_symlink() || reparse(&meta)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(SolarError::io("solar.error.path.stat", &e)),
    }
}

pub fn resolve(root: &Path, rel: &str) -> SolarResult<PathBuf> {
    let mut current = root.to_path_buf();
    if is_link(&current)? {
        return Err(SolarError::denied("solar.error.path.link"));
    }
    for part in parts(rel)? {
        current.push(part);
        if is_link(&current)? {
            return Err(SolarError::denied("solar.error.path.link"));
        }
    }
    Ok(current)
}
