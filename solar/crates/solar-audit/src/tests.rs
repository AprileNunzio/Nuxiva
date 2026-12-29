use ed25519_dalek::SigningKey;

use crate::*;

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn sample(n: u64) -> (Vec<Entry>, Chain) {
    let mut chain = Chain::new(key(1));
    let entries = (0..n)
        .map(|i| chain.append(i, "u1", "user.create", &format!("t{i}")))
        .collect();
    (entries, chain)
}

#[test]
fn intact_chain_verifies() {
    let (entries, chain) = sample(5);
    let verdict = verify(&entries, &chain.verifying_key());
    assert!(verdict.ok);
    assert_eq!(verdict.count, 5);
    assert!(verify(&[], &chain.verifying_key()).ok);
}

#[test]
fn edited_entry_is_detected() {
    let (mut entries, chain) = sample(5);
    entries[2].actor = "u9".to_owned();
    let verdict = verify(&entries, &chain.verifying_key());
    assert_eq!(verdict.broken_at, Some(2));
}

#[test]
fn recomputed_hash_without_the_key_fails_signature() {
    let (mut entries, chain) = sample(3);
    entries[1].actor = "u9".to_owned();
    entries[1].hash = entries[1].recomputed();
    let verdict = verify(&entries, &chain.verifying_key());
    assert_eq!(verdict.broken_at, Some(1));
}

#[test]
fn removed_and_reordered_entries_are_detected() {
    let (entries, chain) = sample(5);
    let mut removed = entries.clone();
    removed.remove(2);
    assert!(!verify(&removed, &chain.verifying_key()).ok);
    let mut swapped = entries;
    swapped.swap(1, 3);
    assert!(!verify(&swapped, &chain.verifying_key()).ok);
}

#[test]
fn wrong_key_is_rejected() {
    let (entries, _) = sample(2);
    assert!(!verify(&entries, &key(2).verifying_key()).ok);
}

#[test]
fn resume_continues_the_chain() {
    let (mut entries, _) = sample(3);
    let mut resumed = Chain::resume(key(1), entries.last());
    entries.push(resumed.append(10, "u1", "app.stop", "solar.widgets"));
    assert!(verify(&entries, &key(1).verifying_key()).ok);
    assert_eq!(entries[3].seq, 3);
}

#[test]
fn fields_are_sanitized_and_bounded() {
    let mut chain = Chain::new(key(1));
    let entry = chain.append(0, "u\n1", &"a".repeat(500), "x\u{0}y");
    assert_eq!(entry.actor, "u1");
    assert_eq!(entry.action.len(), 128);
    assert_eq!(entry.target, "xy");
}

#[test]
fn garbage_signature_does_not_panic() {
    let (mut entries, chain) = sample(2);
    entries[0].sig = "zz".to_owned();
    assert!(!verify(&entries, &chain.verifying_key()).ok);
    entries[0].sig = String::new();
    assert!(!verify(&entries, &chain.verifying_key()).ok);
}
