use std::sync::Arc;

use solar_domain::Entropy;

use crate::ext_tests::Counter;
use crate::{apps, backup, state};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes(&mut self, max: usize) -> Vec<u8> {
        let len = (self.next() as usize) % max;
        (0..len).map(|_| self.next() as u8).collect()
    }
}

#[test]
fn state_and_backup_parsers_never_panic_on_garbage() {
    let entropy: Arc<dyn Entropy> = Arc::new(Counter::new(1));
    let mut rng = Rng(0x5eed_5eed_5eed_5eed);
    for _ in 0..20_000 {
        let raw = rng.bytes(300);
        let _ = state::parse_accounts(&raw);
        let _ = state::parse_credentials(&raw);
        let _ = apps::parse_states(&raw);
        let key: String = (0..64)
            .map(|_| char::from(b"0123456789abcdef"[(rng.next() % 16) as usize]))
            .collect();
        assert!(backup::open(&raw, &key, &entropy).is_err());
    }
}

#[test]
fn backup_blob_with_any_flipped_bit_is_rejected() {
    let dir = crate::ext_tests::scratch();
    std::fs::write(dir.join("accounts.json"), b"{}").expect("write");
    let entropy: Arc<dyn Entropy> = Arc::new(Counter::new(7));
    let created = backup::create(&dir, &entropy, 5).expect("create");
    let blob = std::fs::read(dir.join("backups").join(&created.name)).expect("blob");
    assert!(backup::open(&blob, &created.recovery_key, &entropy).is_ok());
    for index in 0..blob.len() {
        let mut copy = blob.clone();
        copy[index] ^= 0x01;
        assert!(backup::open(&copy, &created.recovery_key, &entropy).is_err());
    }
}
