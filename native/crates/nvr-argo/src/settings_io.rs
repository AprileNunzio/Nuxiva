use std::fs;
use std::path::Path;

use nuxiva_nvr_settings::{NvrSettings, open, seal};

use crate::error::{ArgoError, ArgoResult};
use crate::keys::{random, write_private};

const MAX_FILE: u64 = 131_072;

pub fn load(path: &Path, master: &[u8; 32], data_root: &str) -> ArgoResult<NvrSettings> {
    let Ok(meta) = fs::metadata(path) else {
        return Ok(NvrSettings::defaults(data_root));
    };
    if meta.len() > MAX_FILE {
        return Err(ArgoError::Settings);
    }
    let blob = fs::read(path).map_err(|_| ArgoError::Io)?;
    open(&blob, master).map_err(|_| ArgoError::Settings)
}

pub fn save(path: &Path, settings: &NvrSettings, master: &[u8; 32]) -> ArgoResult<()> {
    let blob = seal(settings, master, &random::<24>()?).map_err(|_| ArgoError::Settings)?;
    write_private(path, &blob)
}
