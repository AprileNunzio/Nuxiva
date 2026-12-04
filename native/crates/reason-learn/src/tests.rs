use std::collections::BTreeMap;

use crate::{
    Finding, LearnError, Outcome, Proposal, Provenance, Store, StoreError, apply, parse, scan, undo,
};

#[derive(Default)]
struct Mem {
    files: BTreeMap<String, String>,
    versioned: bool,
    fail_on: Option<String>,
}

impl Store for Mem {
    fn versioned(&self) -> bool {
        self.versioned
    }
    fn read(&self, path: &str) -> Result<Option<String>, StoreError> {
        Ok(self.files.get(path).cloned())
    }
    fn write(&mut self, path: &str, content: &str) -> Result<(), StoreError> {
        if self.fail_on.as_deref() == Some(path) {
            return Err(StoreError);
        }
        self.files.insert(path.to_owned(), content.to_owned());
        Ok(())
    }
    fn remove(&mut self, path: &str) -> Result<(), StoreError> {
        self.files.remove(path);
        Ok(())
    }
}

fn manifest(items: &[(&str, &str, &str, &[&str])]) -> crate::Manifest {
    let proposals: Vec<serde_json::Value> = items
        .iter()
        .map(|(path, content, prov, sources)| {
            serde_json::json!({"path": path, "content": content, "provenance": prov, "sources": sources})
        })
        .collect();
    parse(&serde_json::json!({ "proposals": proposals }).to_string()).expect("manifest")
}

#[test]
fn parse_rejects_bad_shapes() {
    for bad in [
        "{}",
        "{\"proposals\":[]}",
        "{\"proposals\":[],\"x\":1}",
        &serde_json::json!({"proposals":[{"path":"../etc/x.md","content":"a","provenance":"human","sources":[]}]}).to_string(),
        &serde_json::json!({"proposals":[{"path":"/memory/x.md","content":"a","provenance":"human","sources":[]}]}).to_string(),
        &serde_json::json!({"proposals":[{"path":"other/x.md","content":"a","provenance":"human","sources":[]}]}).to_string(),
        &serde_json::json!({"proposals":[{"path":"memory/X.md","content":"a","provenance":"human","sources":[]}]}).to_string(),
        &serde_json::json!({"proposals":[{"path":"memory/x.txt","content":"a","provenance":"human","sources":[]}]}).to_string(),
        &serde_json::json!({"proposals":[{"path":"memory/x.md","content":"  ","provenance":"human","sources":[]}]}).to_string(),
        &serde_json::json!({"proposals":[{"path":"memory/.h.md","content":"a","provenance":"human","sources":[]}]}).to_string(),
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn duplicates_are_refused() {
    let one =
        serde_json::json!({"path":"memory/a.md","content":"a","provenance":"human","sources":[]});
    let text = serde_json::json!({"proposals":[one.clone(), one]}).to_string();
    assert!(matches!(
        parse(&text),
        Err(LearnError::Invalid("duplicate"))
    ));
}

#[test]
fn self_claims_stay_out_of_grounded_roots() {
    let text = serde_json::json!({"proposals":[{"path":"wiki/a.md","content":"a","provenance":"self_claimed","sources":["s"]}]}).to_string();
    assert!(matches!(
        parse(&text),
        Err(LearnError::Invalid("provenance"))
    ));
    let text = serde_json::json!({"proposals":[{"path":"skills/a.md","content":"a","provenance":"verified","sources":[]}]}).to_string();
    assert!(matches!(
        parse(&text),
        Err(LearnError::Invalid("unsourced"))
    ));
    let ok = serde_json::json!({"proposals":[{"path":"memory/a.md","content":"a","provenance":"self_claimed","sources":[]}]}).to_string();
    assert!(parse(&ok).is_ok());
}

#[test]
fn scan_finds_secrets_and_tricks() {
    assert_eq!(scan("ok\u{202E}text"), Err(Finding::Invisible));
    assert_eq!(scan("a\u{200B}b"), Err(Finding::Invisible));
    assert_eq!(
        scan("-----BEGIN PRIVATE KEY-----"),
        Err(Finding::PrivateKey)
    );
    assert_eq!(scan("key ghp_abcdefghijklmnop1234"), Err(Finding::Secret));
    assert_eq!(
        scan("k=Zx9Qw3Lp7Rt2Vb8Nm4Jh6Gd1Fs5Ka0Ye"),
        Err(Finding::Secret)
    );
    assert_eq!(
        scan("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghijk"),
        Err(Finding::Secret)
    );
    assert_eq!(scan(&"a ".repeat(1500)), Err(Finding::Blob));
    assert_eq!(scan("Preferisce il caffè senza zucchero, alle 7."), Ok(()));
    assert_eq!(
        scan("una/lunga/struttura_di_cartelle_normali_senza_numeri"),
        Ok(())
    );
}

#[test]
fn unversioned_store_gets_dry_run_only() {
    let m = manifest(&[("memory/a.md", "uno", "human", &[])]);
    let mut store = Mem::default();
    let out = apply(&mut store, &m).expect("apply");
    assert_eq!(out, Outcome::DryRun(vec!["memory/a.md".to_owned()]));
    assert!(store.files.is_empty());
}

#[test]
fn rejected_content_blocks_everything() {
    let m = manifest(&[
        ("memory/a.md", "uno", "human", &[]),
        (
            "memory/b.md",
            "token ghp_abcdefghijklmnop1234",
            "human",
            &[],
        ),
    ]);
    let mut store = Mem {
        versioned: true,
        ..Mem::default()
    };
    assert!(matches!(
        apply(&mut store, &m),
        Err(LearnError::Rejected { .. })
    ));
    assert!(store.files.is_empty());
}

#[test]
fn apply_then_undo_restores_exactly() {
    let mut store = Mem {
        versioned: true,
        ..Mem::default()
    };
    store
        .files
        .insert("memory/a.md".to_owned(), "vecchio".to_owned());
    let m = manifest(&[
        ("memory/a.md", "nuovo", "human", &[]),
        ("memory/b.md", "creato", "verified", &[]),
    ]);
    let Outcome::Applied(receipt) = apply(&mut store, &m).expect("apply") else {
        panic!("not applied");
    };
    assert_eq!(receipt.changes.len(), 2);
    assert_eq!(
        store.files.get("memory/a.md").map(String::as_str),
        Some("nuovo")
    );
    undo(&mut store, &receipt).expect("undo");
    assert_eq!(
        store.files.get("memory/a.md").map(String::as_str),
        Some("vecchio")
    );
    assert!(!store.files.contains_key("memory/b.md"));
}

#[test]
fn undo_refuses_when_files_changed_since() {
    let mut store = Mem {
        versioned: true,
        ..Mem::default()
    };
    let m = manifest(&[("memory/a.md", "nuovo", "human", &[])]);
    let Outcome::Applied(receipt) = apply(&mut store, &m).expect("apply") else {
        panic!("not applied");
    };
    store
        .files
        .insert("memory/a.md".to_owned(), "toccato".to_owned());
    assert!(matches!(
        undo(&mut store, &receipt),
        Err(LearnError::Drift(_))
    ));
    assert_eq!(
        store.files.get("memory/a.md").map(String::as_str),
        Some("toccato")
    );
}

#[test]
fn forged_receipt_is_refused() {
    let mut store = Mem {
        versioned: true,
        ..Mem::default()
    };
    let m = manifest(&[("memory/a.md", "nuovo", "human", &[])]);
    let Outcome::Applied(mut receipt) = apply(&mut store, &m).expect("apply") else {
        panic!("not applied");
    };
    receipt.changes[0].path = "memory/z.md".to_owned();
    assert!(matches!(
        undo(&mut store, &receipt),
        Err(LearnError::Invalid("receipt"))
    ));
}

#[test]
fn failed_write_rolls_back() {
    let mut store = Mem {
        versioned: true,
        fail_on: Some("memory/b.md".to_owned()),
        ..Mem::default()
    };
    let m = manifest(&[
        ("memory/a.md", "uno", "human", &[]),
        ("memory/b.md", "due", "human", &[]),
    ]);
    assert!(matches!(apply(&mut store, &m), Err(LearnError::Store)));
    assert!(store.files.is_empty());
}

#[test]
fn identical_content_makes_no_change() {
    let mut store = Mem {
        versioned: true,
        ..Mem::default()
    };
    store
        .files
        .insert("memory/a.md".to_owned(), "uno".to_owned());
    let m = manifest(&[("memory/a.md", "uno", "human", &[])]);
    let Outcome::Applied(receipt) = apply(&mut store, &m).expect("apply") else {
        panic!("not applied");
    };
    assert!(receipt.changes.is_empty());
}

#[test]
fn proposal_validation_is_public() {
    let p = Proposal {
        path: "memory/a.md".to_owned(),
        content: "x".to_owned(),
        provenance: Provenance::Human,
        sources: vec![],
    };
    assert!(p.validate().is_ok());
}
