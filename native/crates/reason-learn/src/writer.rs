use serde::{Deserialize, Serialize};

use crate::error::{LearnError, LearnResult, StoreError};
use crate::manifest::Manifest;
use crate::scan::scan;

pub trait Store {
    fn versioned(&self) -> bool;
    fn read(&self, path: &str) -> Result<Option<String>, StoreError>;
    fn write(&mut self, path: &str, content: &str) -> Result<(), StoreError>;
    fn remove(&mut self, path: &str) -> Result<(), StoreError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub path: String,
    pub before: Option<String>,
    pub after_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub id: String,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Applied(Receipt),
    DryRun(Vec<String>),
}

fn digest(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

fn receipt_id(changes: &[Change]) -> String {
    let mut hasher = blake3::Hasher::new();
    for change in changes {
        hasher.update(change.path.as_bytes());
        hasher.update(&[0]);
        hasher.update(change.after_hash.as_bytes());
        hasher.update(&[0]);
    }
    hasher.finalize().to_hex().to_string()
}

pub fn apply<S: Store>(store: &mut S, manifest: &Manifest) -> LearnResult<Outcome> {
    for proposal in &manifest.proposals {
        proposal.validate()?;
        scan(&proposal.content).map_err(|finding| LearnError::Rejected {
            path: proposal.path.clone(),
            finding: finding.key(),
        })?;
    }
    if !store.versioned() {
        return Ok(Outcome::DryRun(
            manifest.proposals.iter().map(|p| p.path.clone()).collect(),
        ));
    }
    let mut changes: Vec<Change> = Vec::new();
    for proposal in &manifest.proposals {
        let before = store.read(&proposal.path)?;
        if before.as_deref() == Some(proposal.content.as_str()) {
            continue;
        }
        changes.push(Change {
            path: proposal.path.clone(),
            before,
            after_hash: digest(&proposal.content),
        });
    }
    let mut written = 0usize;
    for (change, proposal) in changes.iter().zip(
        manifest
            .proposals
            .iter()
            .filter(|p| changes.iter().any(|c| c.path == p.path)),
    ) {
        if store.write(&change.path, &proposal.content).is_err() {
            rollback(store, changes.iter().take(written));
            return Err(LearnError::Store);
        }
        written = written.saturating_add(1);
    }
    Ok(Outcome::Applied(Receipt {
        id: receipt_id(&changes),
        changes,
    }))
}

fn rollback<'a, S: Store>(store: &mut S, changes: impl DoubleEndedIterator<Item = &'a Change>) {
    for change in changes.rev() {
        let _ = match &change.before {
            Some(text) => store.write(&change.path, text),
            None => store.remove(&change.path),
        };
    }
}

pub fn undo<S: Store>(store: &mut S, receipt: &Receipt) -> LearnResult<()> {
    if receipt.id != receipt_id(&receipt.changes) {
        return Err(LearnError::Invalid("receipt"));
    }
    for change in &receipt.changes {
        let current = store.read(&change.path)?;
        let matches = current.as_deref().map(digest).as_deref() == Some(change.after_hash.as_str());
        if !matches {
            return Err(LearnError::Drift(change.path.clone()));
        }
    }
    rollback(store, receipt.changes.iter());
    Ok(())
}
