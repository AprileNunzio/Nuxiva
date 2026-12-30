use core::fmt;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

pub const MAX_SEGMENT_BYTES: usize = 255;
pub const MAX_PATH_BYTES: usize = 4096;
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VfsPath {
    segments: Vec<String>,
}

fn forbidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '/' | '\\'
                | ':'
                | '*'
                | '?'
                | '"'
                | '<'
                | '>'
                | '|'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{2069}'
                | '\u{feff}'
        )
}

fn check_segment(raw: &str) -> SolarResult<()> {
    let bad = raw.is_empty()
        || raw == "."
        || raw == ".."
        || raw.len() > MAX_SEGMENT_BYTES
        || raw.ends_with('.')
        || raw.ends_with(' ')
        || raw.starts_with(' ')
        || raw.chars().any(forbidden);
    if bad {
        Err(SolarError::invalid("solar.error.vfs.segment"))
    } else {
        Ok(())
    }
}

impl VfsPath {
    #[must_use]
    pub const fn root() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    pub fn parse(raw: &str) -> SolarResult<Self> {
        if raw.len() > MAX_PATH_BYTES || !raw.starts_with('/') {
            return Err(SolarError::invalid("solar.error.vfs.path"));
        }
        if raw == "/" {
            return Ok(Self::root());
        }
        let body = raw.get(1..).unwrap_or_default();
        let mut segments = Vec::new();
        for part in body.split('/') {
            check_segment(part)?;
            segments.push(part.to_owned());
        }
        if segments.len() > MAX_DEPTH {
            return Err(SolarError::limit("solar.error.vfs.depth"));
        }
        Ok(Self { segments })
    }

    pub fn join(&self, name: &str) -> SolarResult<Self> {
        check_segment(name)?;
        if self.segments.len() >= MAX_DEPTH {
            return Err(SolarError::limit("solar.error.vfs.depth"));
        }
        let mut segments = self.segments.clone();
        segments.push(name.to_owned());
        let next = Self { segments };
        if next.to_string().len() > MAX_PATH_BYTES {
            return Err(SolarError::limit("solar.error.vfs.length"));
        }
        Ok(next)
    }

    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        let (_, rest) = self.segments.split_last()?;
        Some(Self {
            segments: rest.to_vec(),
        })
    }

    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.segments.last().map(String::as_str)
    }

    #[must_use]
    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    #[must_use]
    pub fn segment(&self, index: usize) -> Option<&str> {
        self.segments.get(index).map(String::as_str)
    }

    #[must_use]
    pub fn starts_with(&self, prefix: &Self) -> bool {
        self.segments.starts_with(&prefix.segments)
    }

    #[must_use]
    pub const fn depth(&self) -> usize {
        self.segments.len()
    }
}

impl fmt::Display for VfsPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.segments.is_empty() {
            return f.write_str("/");
        }
        for segment in &self.segments {
            f.write_str("/")?;
            f.write_str(segment)?;
        }
        Ok(())
    }
}

impl TryFrom<String> for VfsPath {
    type Error = SolarError;

    fn try_from(value: String) -> SolarResult<Self> {
        Self::parse(&value)
    }
}

impl From<VfsPath> for String {
    fn from(value: VfsPath) -> Self {
        value.to_string()
    }
}
