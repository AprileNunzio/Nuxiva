use std::io::ErrorKind as IoKind;
use std::path::{Path, PathBuf};

use solar_domain::{ErrorKind, SolarError, SolarResult};

use crate::assets::{Asset, AssetSource, BytesAsset};

pub const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024;
const INDEX: &str = "index.html";

#[derive(Debug)]
pub struct DirAssets {
    root: PathBuf,
}

fn content_type(extension: &str) -> Option<&'static str> {
    Some(match extension {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => return None,
    })
}

fn segment_ok(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && segment.len() <= 160
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn relative(path: &str) -> Option<Vec<&str>> {
    let trimmed = path.strip_prefix('/')?;
    if trimmed.is_empty() {
        return Some(vec![INDEX]);
    }
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() > 12 || !parts.iter().all(|p| segment_ok(p)) {
        return None;
    }
    Some(parts)
}

fn extension(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(_, e)| e)
}

fn io_error() -> SolarError {
    SolarError::new(ErrorKind::Io, "solar.error.console.asset_io")
}

impl DirAssets {
    pub fn new(root: &Path) -> SolarResult<Self> {
        let root = root.canonicalize().map_err(|_| io_error())?;
        if !root.is_dir() {
            return Err(SolarError::invalid("solar.error.console.asset_root"));
        }
        Ok(Self { root })
    }

    fn read(&self, parts: &[&str]) -> SolarResult<Option<Vec<u8>>> {
        let mut file = self.root.clone();
        file.extend(parts);
        let real = match file.canonicalize() {
            Ok(real) => real,
            Err(e) if e.kind() == IoKind::NotFound => return Ok(None),
            Err(_) => return Err(io_error()),
        };
        if !real.starts_with(&self.root) || !real.is_file() {
            return Ok(None);
        }
        let size = real.metadata().map_err(|_| io_error())?.len();
        if size > MAX_ASSET_BYTES {
            return Err(SolarError::limit("solar.error.console.asset_size"));
        }
        std::fs::read(&real).map(Some).map_err(|_| io_error())
    }
}

impl AssetSource for DirAssets {
    fn asset(&self, _path: &str) -> Option<Asset> {
        None
    }

    fn bytes_asset(&self, path: &str) -> SolarResult<Option<BytesAsset>> {
        let Some(mut parts) = relative(path) else {
            return Ok(None);
        };
        let last = parts.last().copied().unwrap_or(INDEX);
        let hashed = parts.first() == Some(&"assets");
        if extension(last).is_none() {
            parts = vec![INDEX];
        }
        let name = parts.last().copied().unwrap_or(INDEX);
        let Some(kind) = extension(name).and_then(content_type) else {
            return Ok(None);
        };
        Ok(self.read(&parts)?.map(|body| BytesAsset {
            content_type: kind,
            body,
            immutable: hashed && name != INDEX,
        }))
    }
}
