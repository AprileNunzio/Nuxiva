use std::collections::BTreeMap;

use harness_core::{HarnessError, Lesson, Provenance};
use reason_learn::{Outcome, Store, StoreError};

use super::*;

#[derive(Default)]
struct Mem {
    files: BTreeMap<String, String>,
    versioned: bool,
}

impl Store for Mem {
    fn versioned(&self) -> bool {
        self.versioned
    }

    fn read(&self, path: &str) -> Result<Option<String>, StoreError> {
        Ok(self.files.get(path).cloned())
    }

    fn write(&mut self, path: &str, content: &str) -> Result<(), StoreError> {
        self.files.insert(path.to_owned(), content.to_owned());
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<(), StoreError> {
        self.files.remove(path);
        Ok(())
    }
}

fn lesson(domain: &str, text: &str, provenance: Provenance) -> Lesson {
    Lesson {
        domain: domain.into(),
        text: text.into(),
        provenance,
        gain: 120,
        fingerprint: "abc123".into(),
    }
}

#[test]
fn self_claimed_goes_to_memory_and_promoted_to_skills() {
    let built = build_manifest(&[
        lesson("legal", "cite sources", Provenance::SelfClaimed),
        lesson("legal", "check dates", Provenance::Human),
    ])
    .expect("built");
    let paths: Vec<&str> = built
        .manifest
        .proposals
        .iter()
        .map(|p| p.path.as_str())
        .collect();
    assert!(paths[0].starts_with("memory/harness/legal-"));
    assert!(paths[1].starts_with("skills/harness/legal-"));
    assert!(
        built.manifest.proposals[1]
            .sources
            .contains(&"harness:abc123".to_owned())
    );
    assert_eq!(built.skipped, 0);
}

#[test]
fn skips_duplicates_unsafe_text_and_odd_domains() {
    let built = build_manifest(&[
        lesson("legal", "cite sources", Provenance::SelfClaimed),
        lesson("legal", "cite sources", Provenance::SelfClaimed),
        lesson(".hidden", "ok text", Provenance::SelfClaimed),
    ])
    .expect("built");
    assert_eq!(built.manifest.proposals.len(), 2);
    assert_eq!(built.skipped, 1);
    assert!(
        built.manifest.proposals[1]
            .path
            .starts_with("memory/harness/hidden-")
    );
    assert_eq!(build_manifest(&[]), Err(HarnessError::EmptyContent));
}

#[test]
fn caps_batch_size() {
    let many: Vec<Lesson> = (0..20)
        .map(|i| lesson("d", &format!("lesson {i}"), Provenance::SelfClaimed))
        .collect();
    let built = build_manifest(&many).expect("built");
    assert_eq!(built.manifest.proposals.len(), reason_learn::MAX_PROPOSALS);
    assert_eq!(built.skipped, 12);
}

#[test]
fn commit_writes_only_to_versioned_stores() {
    let lessons = [lesson("legal", "cite sources", Provenance::SelfClaimed)];
    let mut dry = Mem::default();
    let (outcome, _) = commit(&mut dry, &lessons).expect("dry");
    assert!(matches!(outcome, Outcome::DryRun(_)));
    assert!(dry.files.is_empty());
    let mut live = Mem {
        versioned: true,
        ..Mem::default()
    };
    let (outcome, _) = commit(&mut live, &lessons).expect("live");
    assert!(matches!(outcome, Outcome::Applied(_)));
    assert_eq!(live.files.len(), 1);
}
