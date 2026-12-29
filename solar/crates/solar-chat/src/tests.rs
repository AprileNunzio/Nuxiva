use std::fs;
use std::sync::Arc;

use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_domain::{ProjectId, Role};
use solar_vault::{StaticKeySource, Vault};

use crate::*;

fn make(dir: &tempfile::TempDir, key: u8, project: u8) -> ConversationStore {
    make_after(dir, key, project, 0)
}

fn make_after(dir: &tempfile::TempDir, key: u8, project: u8, skip: usize) -> ConversationStore {
    use solar_domain::Entropy;
    let entropy = Arc::new(CounterEntropy::default());
    for _ in 0..skip {
        entropy.fill(&mut [0u8; 16]).expect("fill");
    }
    let vault =
        Vault::from_source(&StaticKeySource::new([key; 32]), entropy.clone()).expect("vault");
    ConversationStore::new(
        dir.path().to_path_buf(),
        ProjectId::from_bytes([project; 16]),
        Arc::new(vault),
        Arc::new(FixedClock::new(5)),
        entropy,
    )
}

#[test]
fn roundtrip_and_list() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = make(&dir, 1, 1);
    let c = s.create("Prima chat").expect("create");
    s.append(c.id, Role::User, "ciao").expect("a");
    s.append(c.id, Role::Assistant, "salve").expect("b");
    let msgs = s.load(c.id).expect("load");
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[1].text.as_str(), "salve");
    let list = s.list().expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].title.as_str(), "Prima chat");
}

#[test]
fn ciphertext_hides_plaintext() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = make(&dir, 1, 1);
    let c = s.create("t").expect("create");
    s.append(c.id, Role::User, "parola-segreta-xyz").expect("a");
    let raw = fs::read(dir.path().join(format!("{}.nxc", c.id))).expect("raw");
    assert!(!raw.windows(10).any(|w| w == b"parola-seg"));
}

#[test]
fn wrong_key_or_project_cannot_read() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = make(&dir, 1, 1);
    let c = s.create("t").expect("create");
    s.append(c.id, Role::User, "x").expect("a");
    assert!(make(&dir, 2, 1).load(c.id).is_err());
    assert!(make(&dir, 1, 2).load(c.id).is_err());
}

#[test]
fn tamper_and_reorder_are_detected() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = make(&dir, 1, 1);
    let c = s.create("t").expect("create");
    for t in ["uno", "due", "tre"] {
        s.append(c.id, Role::User, t).expect("a");
    }
    let path = dir.path().join(format!("{}.nxc", c.id));
    let original = fs::read(&path).expect("raw");
    let mut flipped = original.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 1;
    fs::write(&path, &flipped).expect("w");
    assert!(s.load(c.id).is_err());
    fs::write(&path, &original[..original.len() - 3]).expect("w");
    assert!(s.load(c.id).is_err());
    fs::write(&path, &original).expect("w");
    assert_eq!(s.load(c.id).expect("ok").len(), 3);
}

#[test]
fn rejects_bad_input_and_unknown_conversation() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = make(&dir, 1, 1);
    assert!(s.create("a/b").is_err());
    let c = s.create("t").expect("create");
    assert!(s.append(c.id, Role::User, "").is_err());
    let other = solar_domain::ConversationId::from_bytes([9; 16]);
    assert!(s.append(other, Role::User, "x").is_err());
    assert!(s.load(other).is_err());
}

#[test]
fn unreadable_conversation_is_reported_and_does_not_block_listing() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut old = make(&dir, 1, 1);
    let lost = old.create("vecchia").expect("create");
    let mut current = make_after(&dir, 2, 1, 50);
    let fresh = current.create("nuova").expect("create");
    let listing = current.list_with_damage().expect("listing");
    assert_eq!(listing.readable.len(), 1);
    assert_eq!(listing.readable[0].id, fresh.id);
    assert_eq!(listing.damaged.len(), 1);
    assert_eq!(listing.damaged[0].id, lost.id);
    assert_eq!(listing.damaged[0].reason, "solar.error.vault.open");
    assert!(current.list().is_err());
    assert!(dir.path().join(format!("{}.nxc", lost.id)).exists());
}
