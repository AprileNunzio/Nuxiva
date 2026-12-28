use crate::*;

fn ring() -> KeyRing {
    let mut r = KeyRing::new();
    let _ = r.install("2026-12-28", [1u8; 32]);
    let _ = r.install("2026-12-29", [2u8; 32]);
    r
}

fn nonce(i: u8) -> [u8; 24] {
    [i; 24]
}

#[test]
fn append_and_read_round_trip() {
    let r = ring();
    let mut j = Journal::new();
    let s = j
        .append(&r, "2026-12-28", 10, b"evento uno", nonce(1))
        .unwrap_or(u64::MAX);
    assert_eq!(j.read(&r, s), Ok(b"evento uno".to_vec()));
    assert!(j.verify().is_ok());
}

#[test]
fn chain_detects_tampering() {
    let r = ring();
    let mut j = Journal::new();
    for i in 0..3u8 {
        let _ = j.append(&r, "2026-12-28", u64::from(i), b"x", nonce(i));
    }
    assert!(j.verify().is_ok());
    j.tamper_for_test(1);
    assert_eq!(j.verify(), Err(StoreError::Chain));
    assert_eq!(j.read(&r, 1), Err(StoreError::Crypto));
}

#[test]
fn crypto_erase_makes_day_unreadable_but_keeps_chain() {
    let mut r = ring();
    let mut j = Journal::new();
    let a = j
        .append(&r, "2026-12-28", 1, b"a", nonce(1))
        .unwrap_or(u64::MAX);
    let b = j
        .append(&r, "2026-12-29", 2, b"b", nonce(2))
        .unwrap_or(u64::MAX);
    assert!(r.erase("2026-12-28"));
    assert_eq!(j.read(&r, a), Err(StoreError::KeyErased));
    assert_eq!(j.read(&r, b), Ok(b"b".to_vec()));
    assert!(j.verify().is_ok());
    assert_eq!(
        r.install("2026-12-28", [9u8; 32]),
        Err(StoreError::KeyErased)
    );
}

#[test]
fn rejects_bad_day_oversize_and_missing_key() {
    let r = ring();
    let mut j = Journal::new();
    assert_eq!(
        j.append(&r, "28-12-2026", 1, b"x", nonce(1)),
        Err(StoreError::Day)
    );
    assert_eq!(
        j.append(&r, "2026-12-28", 1, &vec![0u8; MAX_BYTES + 1], nonce(1)),
        Err(StoreError::TooLarge)
    );
    assert_eq!(
        j.append(&r, "2027-01-01", 1, b"x", nonce(1)),
        Err(StoreError::KeyErased)
    );
}

const MAX_BYTES: usize = crate::journal::MAX_PAYLOAD;
