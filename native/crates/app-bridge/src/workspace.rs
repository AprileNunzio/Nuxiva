use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{LinkError, LinkResult, check};

pub const MAX_REL_BYTES: usize = 240;
pub const MAX_DEPTH: usize = 16;
pub const MAX_FILE_BYTES: usize = 8 << 20;
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Read,
    ReadWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Read,
    Write,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrantSpec {
    pub alias: String,
    pub root: PathBuf,
    pub access: Access,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    alias: String,
    root: PathBuf,
    access: Access,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Workspace {
    grants: Vec<Grant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub grant: String,
    pub path: String,
}

fn valid_alias(alias: &str) -> bool {
    (1..=32).contains(&alias.len())
        && alias
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn valid_component(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    !part.is_empty()
        && part.len() <= 96
        && part != "."
        && part != ".."
        && !part.ends_with('.')
        && !part.ends_with(' ')
        && !part.starts_with(' ')
        && !RESERVED.contains(&stem.as_str())
        && part
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ' ' | '(' | ')'))
}

pub fn split_relative(raw: &str) -> LinkResult<Vec<&str>> {
    check(!raw.is_empty() && raw.len() <= MAX_REL_BYTES, "path.length")?;
    let parts: Vec<&str> = raw.split('/').collect();
    check(parts.len() <= MAX_DEPTH, "path.depth")?;
    check(parts.iter().all(|p| valid_component(p)), "path.component")?;
    Ok(parts)
}

#[must_use]
pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

impl Grant {
    pub fn new(spec: GrantSpec) -> LinkResult<Self> {
        check(valid_alias(&spec.alias), "grant.alias")?;
        check(spec.root.is_absolute(), "grant.root")?;
        let normal = spec
            .root
            .components()
            .filter(|c| matches!(c, Component::Normal(_)))
            .count();
        check(normal >= 2, "grant.root")?;
        check(!is_link(&spec.root), "grant.root")?;
        let root = fs::canonicalize(&spec.root).map_err(|_| LinkError::Missing("grant.root"))?;
        check(root.is_dir(), "grant.root")?;
        Ok(Self {
            alias: spec.alias,
            root,
            access: spec.access,
        })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl Workspace {
    pub fn new(specs: Vec<GrantSpec>) -> LinkResult<Self> {
        check(specs.len() <= 64, "grants")?;
        let mut grants: Vec<Grant> = Vec::with_capacity(specs.len());
        for spec in specs {
            let grant = Grant::new(spec)?;
            check(grants.iter().all(|g| g.alias != grant.alias), "grant.alias")?;
            grants.push(grant);
        }
        Ok(Self { grants })
    }

    fn grant(&self, alias: &str) -> LinkResult<&Grant> {
        self.grants
            .iter()
            .find(|g| g.alias == alias)
            .ok_or(LinkError::Denied("grant"))
    }

    pub fn resolve(&self, at: &Location, need: Need) -> LinkResult<PathBuf> {
        let grant = self.grant(&at.grant)?;
        if need == Need::Write && grant.access != Access::ReadWrite {
            return Err(LinkError::Denied("read_only"));
        }
        let mut path = grant.root.clone();
        for part in split_relative(&at.path)? {
            path.push(part);
            if is_link(&path) {
                return Err(LinkError::Denied("symlink"));
            }
        }
        let mut probe = path.as_path();
        while !probe.exists() {
            probe = probe.parent().ok_or(LinkError::Denied("escape"))?;
        }
        let real = fs::canonicalize(probe).map_err(|_| LinkError::Io)?;
        check(real.starts_with(&grant.root), "path.escape")?;
        Ok(path)
    }

    pub fn join(&self, base: &Location, rel: &str) -> LinkResult<Location> {
        split_relative(rel)?;
        Ok(Location {
            grant: base.grant.clone(),
            path: format!("{}/{rel}", base.path),
        })
    }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> LinkResult<()> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(LinkError::Budget);
    }
    let parent = path.parent().ok_or(LinkError::Io)?;
    fs::create_dir_all(parent).map_err(|_| LinkError::Io)?;
    if is_link(path) || path.is_dir() {
        return Err(LinkError::Denied("target"));
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(LinkError::Io)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let temp = parent.join(format!(".{name}.{}.{stamp}.part", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|_| LinkError::Io)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        drop(fs::remove_file(&temp));
        return Err(LinkError::Io);
    }
    fs::rename(&temp, path).map_err(|_| {
        drop(fs::remove_file(&temp));
        LinkError::Io
    })
}

pub fn read_limited(path: &Path, limit: usize) -> LinkResult<Vec<u8>> {
    let meta = fs::symlink_metadata(path).map_err(|_| LinkError::Missing("file"))?;
    check(meta.is_file(), "path.not_file")?;
    if usize::try_from(meta.len()).unwrap_or(usize::MAX) > limit {
        return Err(LinkError::Budget);
    }
    fs::read(path).map_err(|_| LinkError::Io)
}
