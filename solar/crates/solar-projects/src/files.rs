use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use solar_domain::{Entropy, SolarError, SolarResult};

use crate::confine::{is_link, resolve};
use crate::fsio::atomic_write;

pub const MAX_FILE_BYTES: u64 = 8 << 20;
const MAX_ENTRIES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub len: u64,
}

#[derive(Debug, Clone)]
pub struct ProjectFiles {
    root: PathBuf,
    entropy: Arc<dyn Entropy>,
}

impl ProjectFiles {
    pub(crate) fn new(root: PathBuf, entropy: Arc<dyn Entropy>) -> Self {
        Self { root, entropy }
    }

    pub fn resolve(&self, rel: &str) -> SolarResult<PathBuf> {
        resolve(&self.root, rel)
    }

    pub fn read(&self, rel: &str) -> SolarResult<Vec<u8>> {
        let path = resolve(&self.root, rel)?;
        let meta = fs::metadata(&path).map_err(|e| SolarError::io("solar.error.fs.read", &e))?;
        if !meta.is_file() {
            return Err(SolarError::invalid("solar.error.fs.not_file"));
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(SolarError::limit("solar.error.fs.too_large"));
        }
        fs::read(&path).map_err(|e| SolarError::io("solar.error.fs.read", &e))
    }

    pub fn write(&self, rel: &str, bytes: &[u8]) -> SolarResult<()> {
        if rel.is_empty() {
            return Err(SolarError::invalid("solar.error.path.empty"));
        }
        if u64::try_from(bytes.len()).map_or(true, |n| n > MAX_FILE_BYTES) {
            return Err(SolarError::limit("solar.error.fs.too_large"));
        }
        let path = resolve(&self.root, rel)?;
        if path.is_dir() {
            return Err(SolarError::invalid("solar.error.fs.is_dir"));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| SolarError::io("solar.error.fs.mkdir", &e))?;
            if is_link(parent)? {
                return Err(SolarError::denied("solar.error.path.link"));
            }
        }
        atomic_write(&path, bytes, self.entropy.as_ref())
    }

    pub fn mkdir(&self, rel: &str) -> SolarResult<()> {
        let path = resolve(&self.root, rel)?;
        fs::create_dir_all(&path).map_err(|e| SolarError::io("solar.error.fs.mkdir", &e))
    }

    pub fn remove(&self, rel: &str) -> SolarResult<()> {
        if rel.is_empty() {
            return Err(SolarError::denied("solar.error.path.empty"));
        }
        let path = resolve(&self.root, rel)?;
        let meta = fs::metadata(&path).map_err(|e| SolarError::io("solar.error.fs.remove", &e))?;
        let result = if meta.is_dir() {
            fs::remove_dir(&path)
        } else {
            fs::remove_file(&path)
        };
        result.map_err(|e| SolarError::io("solar.error.fs.remove", &e))
    }

    pub fn list(&self, rel: &str) -> SolarResult<Vec<Entry>> {
        let path = resolve(&self.root, rel)?;
        let reader = fs::read_dir(&path).map_err(|e| SolarError::io("solar.error.fs.list", &e))?;
        let mut out = Vec::new();
        for item in reader {
            let item = item.map_err(|e| SolarError::io("solar.error.fs.list", &e))?;
            if out.len() >= MAX_ENTRIES {
                return Err(SolarError::limit("solar.error.fs.too_many"));
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with(".solar-tmp-") || is_link(&item.path())? {
                continue;
            }
            let meta = item
                .metadata()
                .map_err(|e| SolarError::io("solar.error.fs.list", &e))?;
            out.push(Entry {
                name,
                is_dir: meta.is_dir(),
                len: if meta.is_file() { meta.len() } else { 0 },
            });
        }
        out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
        Ok(out)
    }
}
