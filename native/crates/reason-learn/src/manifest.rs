use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::{LearnError, LearnResult};

pub const MAX_PROPOSALS: usize = 8;
pub const MAX_CONTENT: usize = 16 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 128 * 1024;
pub const MAX_DEPTH: usize = 4;
pub const MAX_SOURCES: usize = 8;
pub const ROOTS: [&str; 3] = ["memory", "wiki", "skills"];
const GROUNDED_ROOTS: [&str; 2] = ["wiki", "skills"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Verified,
    Human,
    SelfClaimed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub path: String,
    pub content: String,
    pub provenance: Provenance,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub proposals: Vec<Proposal>,
}

fn component_ok(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= 64
        && !part.starts_with('.')
        && part.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
        })
}

#[must_use]
pub fn root_of(path: &str) -> Option<&str> {
    path.split('/').next()
}

pub(crate) fn path_ok(path: &str) -> bool {
    if path.len() > 200
        || !std::path::Path::new(path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        || path.contains("..")
    {
        return false;
    }
    let parts: Vec<&str> = path.split('/').collect();
    parts.len() >= 2
        && parts.len() <= MAX_DEPTH
        && parts.first().is_some_and(|root| ROOTS.contains(root))
        && parts.iter().all(|p| component_ok(p))
}

fn source_ok(source: &str) -> bool {
    !source.is_empty() && source.len() <= 200 && !source.chars().any(char::is_control)
}

impl Proposal {
    pub fn validate(&self) -> LearnResult<()> {
        if !path_ok(&self.path) {
            return Err(LearnError::Invalid("path"));
        }
        if self.content.trim().is_empty() || self.content.len() > MAX_CONTENT {
            return Err(LearnError::Invalid("content"));
        }
        if self.sources.len() > MAX_SOURCES || !self.sources.iter().all(|s| source_ok(s)) {
            return Err(LearnError::Invalid("sources"));
        }
        let grounded = root_of(&self.path).is_some_and(|r| GROUNDED_ROOTS.contains(&r));
        if grounded && self.provenance == Provenance::SelfClaimed {
            return Err(LearnError::Invalid("provenance"));
        }
        if grounded && self.sources.is_empty() {
            return Err(LearnError::Invalid("unsourced"));
        }
        Ok(())
    }
}

pub fn parse(text: &str) -> LearnResult<Manifest> {
    if text.len() > MAX_MANIFEST_BYTES {
        return Err(LearnError::Invalid("size"));
    }
    let manifest: Manifest = serde_json::from_str(text)?;
    if manifest.proposals.is_empty() || manifest.proposals.len() > MAX_PROPOSALS {
        return Err(LearnError::Invalid("count"));
    }
    let mut seen = BTreeSet::new();
    for proposal in &manifest.proposals {
        proposal.validate()?;
        if !seen.insert(proposal.path.as_str()) {
            return Err(LearnError::Invalid("duplicate"));
        }
    }
    Ok(manifest)
}
