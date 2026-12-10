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

mod inbox_tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use harness_core::{Candidate, Component, Edit, Op, Scope};

    use crate::{MAX_BATCH, deliver, render};

    fn edit(component: Component, name: &str, content: Option<&str>) -> Edit {
        Edit {
            component,
            name: name.into(),
            op: content.map_or(Op::Remove, |c| Op::Set { content: c.into() }),
            rationale: "because".into(),
        }
    }

    fn candidate(edits: Vec<Edit>) -> Candidate {
        Candidate {
            scope: Scope::General,
            edits,
        }
    }

    fn scratch(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let dir = std::env::temp_dir().join(format!("hl-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn renders_python_compatible_documents() {
        let candidates = [candidate(vec![
            edit(Component::Guardrails, "strict", Some("never leak")),
            edit(Component::Skills, "old", None),
            edit(Component::Skills, "_bad", Some("x")),
        ])];
        let (documents, skipped) = render("legal", &candidates).expect("render");
        assert_eq!(skipped, 1);
        let parsed: serde_json::Value = serde_json::from_str(&documents[0]).expect("json");
        assert_eq!(parsed["items"][0]["component"], "guardrails");
        assert_eq!(parsed["items"][0]["op"], "set");
        assert_eq!(parsed["items"][1]["op"], "remove");
        assert!(parsed["items"][1]["content"].is_null());
        assert!(render("../x", &candidates).is_err());
    }

    #[test]
    fn splits_into_batches() {
        let many = candidate(
            (0..=(MAX_BATCH * 2))
                .map(|i| edit(Component::Skills, &format!("s{i}"), Some("v")))
                .collect(),
        );
        let (documents, skipped) = render("d", &[many]).expect("render");
        assert_eq!((documents.len(), skipped), (3, 0));
    }

    #[test]
    fn delivers_private_idempotent_files() {
        let dir = scratch("ok");
        let candidates = [candidate(vec![edit(Component::Plugins, "p1", Some("v"))])];
        assert_eq!(deliver(&dir, "legal", &candidates).expect("first"), (1, 0));
        assert_eq!(deliver(&dir, "legal", &candidates).expect("again"), (0, 0));
        let entries: Vec<_> = std::fs::read_dir(&dir).expect("ls").flatten().collect();
        assert_eq!(entries.len(), 1);
        let mode = entries[0].metadata().expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert!(entries[0].file_name().to_string_lossy().ends_with(".json"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_relative_missing_and_symlinked_inboxes() {
        let candidates = [candidate(vec![edit(Component::Plugins, "p1", Some("v"))])];
        assert!(deliver(std::path::Path::new("rel"), "d", &candidates).is_err());
        assert!(deliver(&scratch("gone").join("missing"), "d", &candidates).is_err());
        let real = scratch("real");
        let link = scratch("link").join("l");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        assert!(deliver(&link, "d", &candidates).is_err());
        let _ = std::fs::remove_dir_all(&real);
    }
}
