use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path};

use serde::Serialize;

use crate::error::{ForgeError, ForgeResult};
use crate::render;
use crate::spec::Site;
use crate::style;

pub const MAX_SITE_BYTES: usize = 8 << 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Built {
    pub name: String,
    pub bytes: usize,
}

pub fn build(site: &Site) -> ForgeResult<Vec<(String, String)>> {
    let mut files = Vec::with_capacity(site.pages.len().saturating_add(3));
    for page in &site.pages {
        files.push((format!("{}.html", page.slug), render::page(site, page)?));
    }
    files.push(("style.css".to_owned(), style::css(&site.theme)?));
    files.push(("robots.txt".to_owned(), render::robots(site)));
    if let Some(map) = render::sitemap(site) {
        files.push(("sitemap.xml".to_owned(), map));
    }
    let total = files
        .iter()
        .fold(0usize, |sum, (_, body)| sum.saturating_add(body.len()));
    if total > MAX_SITE_BYTES {
        return Err(ForgeError::Budget);
    }
    Ok(files)
}

pub fn safe_dir(dir: &Path) -> ForgeResult<()> {
    if !dir.is_absolute() || dir.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(ForgeError::Invalid("out_dir"));
    }
    let meta = fs::symlink_metadata(dir).map_err(|_| ForgeError::Io("out_dir_missing"))?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(ForgeError::Invalid("out_dir"));
    }
    if fs::read_dir(dir)
        .map_err(|_| ForgeError::Io("out_dir_unreadable"))?
        .next()
        .is_some()
    {
        return Err(ForgeError::Invalid("out_dir_not_empty"));
    }
    Ok(())
}

fn create(path: &Path) -> std::io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o644);
    }
    options.open(path)
}

pub fn write(dir: &Path, files: &[(String, String)]) -> ForgeResult<Vec<Built>> {
    safe_dir(dir)?;
    files
        .iter()
        .map(|(name, body)| {
            let mut file = create(&dir.join(name)).map_err(|_| ForgeError::Io("create"))?;
            file.write_all(body.as_bytes())
                .map_err(|_| ForgeError::Io("write"))?;
            file.sync_all().map_err(|_| ForgeError::Io("sync"))?;
            Ok(Built {
                name: name.clone(),
                bytes: body.len(),
            })
        })
        .collect()
}
