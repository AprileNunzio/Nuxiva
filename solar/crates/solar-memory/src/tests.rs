use std::sync::Arc;

use solar_domain::testing::CounterEntropy;
use solar_vault::{StaticKeySource, Vault};

use super::*;

fn key(s: &str) -> MemoryKey {
    MemoryKey::parse(s).expect("key")
}

fn text(s: &str) -> MemoryText {
    MemoryText::parse(s).expect("text")
}

fn vault(seed: u8) -> Vault {
    Vault::from_source(
        &StaticKeySource::new([seed; 32]),
        Arc::new(CounterEntropy::default()),
    )
    .expect("vault")
}

#[derive(Debug)]
struct LetterEmbedder;

impl Embedder for LetterEmbedder {
    fn embed(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.0; 26];
        for b in text.to_lowercase().bytes().filter(u8::is_ascii_lowercase) {
            v[usize::from(b - b'a')] += 1.0;
        }
        v
    }
}

#[test]
fn versions_and_revert() {
    let mut store = MemoryStore::new();
    let k = key("stile");
    assert_eq!(
        store.put(MemoryLevel::User, &k, text("uno"), 1).expect("p"),
        1
    );
    assert_eq!(
        store.put(MemoryLevel::User, &k, text("due"), 2).expect("p"),
        2
    );
    assert_eq!(store.revert(MemoryLevel::User, &k, 1, 3).expect("r"), 3);
    assert_eq!(store.get(MemoryLevel::User, &k).expect("g").as_str(), "uno");
    assert_eq!(store.history(MemoryLevel::User, &k).len(), 3);
    assert!(store.revert(MemoryLevel::User, &k, 99, 4).is_err());
}

#[test]
fn levels_are_isolated_and_forget_removes_history() {
    let mut store = MemoryStore::new();
    let k = key("nota");
    store
        .put(MemoryLevel::Project, &k, text("a"), 1)
        .expect("p");
    assert!(store.get(MemoryLevel::User, &k).is_none());
    store.forget(MemoryLevel::Project, &k).expect("f");
    assert!(store.history(MemoryLevel::Project, &k).is_empty());
    assert!(store.forget(MemoryLevel::Project, &k).is_err());
}

#[test]
fn revision_cap_enforced() {
    let mut store = MemoryStore::new();
    let k = key("k");
    for i in 0..(MAX_REVISIONS + 5) {
        store
            .put(MemoryLevel::Session, &k, text(&format!("v{i}")), 0)
            .expect("p");
    }
    assert_eq!(store.history(MemoryLevel::Session, &k).len(), MAX_REVISIONS);
}

#[test]
fn rejects_hostile_input() {
    assert!(MemoryKey::parse("../x").is_err());
    assert!(MemoryKey::parse("").is_err());
    assert!(MemoryText::parse("   ").is_err());
    assert!(MemoryText::parse("a\u{202E}b").is_err());
    assert!(MemoryText::parse("a\0b").is_err());
    assert!(MemoryText::parse(&"x".repeat(MAX_TEXT_BYTES + 1)).is_err());
    assert!(MemoryText::parse("riga\ncon\ttab").is_ok());
}

#[test]
fn lexical_and_hybrid_search() {
    let mut store = MemoryStore::new();
    store
        .put(
            MemoryLevel::User,
            &key("a"),
            text("Preferisco temi scuri"),
            1,
        )
        .expect("p");
    store
        .put(
            MemoryLevel::User,
            &key("b"),
            text("Il server gira su Debian"),
            1,
        )
        .expect("p");
    let hits = store.search("server debian", 5, None);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key.as_str(), "b");
    let hybrid = store.search("scuri", 5, Some(&LetterEmbedder));
    assert_eq!(hybrid[0].key.as_str(), "a");
    assert!(store.search("zzz", 5, None).is_empty());
}

#[test]
fn consolidation_requires_approval() {
    let mut store = MemoryStore::new();
    let mut c = Consolidator::new();
    let id = c
        .propose(MemoryLevel::Project, key("decisione"), text("usare Rust"))
        .expect("prop");
    assert!(store.is_empty());
    assert_eq!(c.approve(id, &mut store, 5).expect("ok"), 1);
    assert!(c.approve(id, &mut store, 6).is_err());
    let id2 = c
        .propose(MemoryLevel::Project, key("altro"), text("x"))
        .expect("prop");
    c.reject(id2).expect("rej");
    assert_eq!(store.len(), 1);
    assert_eq!(c.pending().count(), 0);
}

#[test]
fn sealed_snapshot_roundtrip_and_tamper() {
    let mut store = MemoryStore::new();
    store
        .put(MemoryLevel::User, &key("s"), text("segreto"), 1)
        .expect("p");
    let blob = export_sealed(&store, &vault(1)).expect("seal");
    assert!(!blob.windows(7).any(|w| w == b"segreto"));
    assert_eq!(import_sealed(&blob, &vault(1)).expect("open"), store);
    assert!(import_sealed(&blob, &vault(2)).is_err());
    let mut bad = blob;
    bad[30] ^= 1;
    assert!(import_sealed(&bad, &vault(1)).is_err());
}
