use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path};

use serde::Serialize;

use crate::error::{WebError, WebResult};
use crate::generate::File;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    pub path: String,
    pub bytes: usize,
}

#[must_use]
pub fn relative_ok(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 200
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

fn create(path: &Path, executable: bool) -> std::io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if executable { 0o755 } else { 0o644 });
    }
    #[cfg(not(unix))]
    let _ = executable;
    options.open(path)
}

pub fn write(dir: &Path, files: &[File]) -> WebResult<Vec<Written>> {
    site_forge::safe_dir(dir)?;
    let mut written = Vec::with_capacity(files.len());
    for file in files {
        if !relative_ok(&file.path) {
            return Err(WebError::Invalid("path"));
        }
        let target = dir.join(&file.path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|_| WebError::Io("mkdir"))?;
            let real = fs::canonicalize(parent).map_err(|_| WebError::Io("mkdir"))?;
            let root = fs::canonicalize(dir).map_err(|_| WebError::Io("root"))?;
            if !real.starts_with(&root) {
                return Err(WebError::Invalid("path"));
            }
        }
        let mut handle = create(&target, file.executable).map_err(|_| WebError::Io("create"))?;
        handle
            .write_all(file.body.as_bytes())
            .map_err(|_| WebError::Io("write"))?;
        handle.sync_all().map_err(|_| WebError::Io("sync"))?;
        written.push(Written {
            path: file.path.clone(),
            bytes: file.body.len(),
        });
    }
    Ok(written)
}
