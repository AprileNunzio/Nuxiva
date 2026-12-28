use std::sync::Arc;

use solar_domain::testing::CounterEntropy;

use crate::*;

fn vault(seed: u8) -> Vault {
    Vault::from_source(
        &StaticKeySource::new([seed; 32]),
        Arc::new(CounterEntropy::default()),
    )
    .expect("vault")
}

#[test]
fn roundtrip() {
    let v = vault(1);
    let blob = v.seal(b"ctx", b"segreto").expect("seal");
    assert_eq!(blob.len(), b"segreto".len() + OVERHEAD);
    assert_eq!(v.open(b"ctx", &blob).expect("open"), b"segreto");
}

#[test]
fn nonces_are_unique() {
    let v = vault(1);
    assert_ne!(
        v.seal(b"c", b"x").expect("a"),
        v.seal(b"c", b"x").expect("b")
    );
}

#[test]
fn wrong_aad_wrong_key_and_tamper_fail() {
    let v = vault(1);
    let blob = v.seal(b"ctx", b"segreto").expect("seal");
    assert!(v.open(b"other", &blob).is_err());
    assert!(vault(2).open(b"ctx", &blob).is_err());
    let mut bad = blob.clone();
    let last = bad.len() - 1;
    bad[last] ^= 1;
    assert!(v.open(b"ctx", &bad).is_err());
    assert!(v.open(b"ctx", &blob[..10]).is_err());
    assert!(v.open(b"ctx", &[]).is_err());
    let mut ver = blob;
    ver[0] = 9;
    assert!(v.open(b"ctx", &ver).is_err());
}

#[test]
fn debug_never_leaks() {
    assert_eq!(format!("{:?}", Key::from_bytes([7; 32])), "Key(redacted)");
}
