use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::error::{RegistryError, RegistryResult};
use crate::registry::{MAX_DOCUMENT_BYTES, Registry};

pub const MAX_BUNDLE_FILES: usize = 4096;
pub const MAX_BUNDLE_DEPTH: usize = 8;

pub fn read_document(path: &Path) -> RegistryResult<Vec<u8>> {
    let limit = u64::try_from(MAX_DOCUMENT_BYTES)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut bytes))
        .map_err(|_| RegistryError::Invalid("read"))?;
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(RegistryError::TooLarge);
    }
    Ok(bytes)
}

pub fn bundle_files(root: &Path) -> RegistryResult<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0_usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_BUNDLE_DEPTH {
            return Err(RegistryError::Invalid("bundle_depth"));
        }
        let entries = std::fs::read_dir(&dir).map_err(|_| RegistryError::Invalid("read"))?;
        for entry in entries {
            let entry = entry.map_err(|_| RegistryError::Invalid("read"))?;
            let kind = entry
                .file_type()
                .map_err(|_| RegistryError::Invalid("read"))?;
            let path = entry.path();
            if kind.is_symlink() {
                return Err(RegistryError::Invalid("bundle_symlink"));
            }
            if kind.is_dir() {
                stack.push((path, depth.saturating_add(1)));
            } else if kind.is_file() && path.extension().is_some_and(|e| e == "json") {
                found.push(path);
            }
        }
        if found.len() > MAX_BUNDLE_FILES {
            return Err(RegistryError::TooLarge);
        }
    }
    found.sort();
    Ok(found)
}

impl Registry {
    pub fn from_path(path: &Path) -> RegistryResult<Self> {
        let metadata =
            std::fs::symlink_metadata(path).map_err(|_| RegistryError::Invalid("read"))?;
        if metadata.is_file() {
            return Self::from_document(&read_document(path)?);
        }
        if !metadata.is_dir() {
            return Err(RegistryError::Invalid("bundle"));
        }
        let mut registry = Self::new();
        for file in bundle_files(path)? {
            registry.merge_document(&read_document(&file)?)?;
        }
        Ok(registry)
    }
}
