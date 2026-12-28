use crate::*;

fn e(i: u64) -> Entry {
    Entry {
        id: format!("s{i}"),
        start_ms: i.saturating_mul(10_000),
        duration_ms: 10_000,
        bytes: 100,
    }
}

#[test]
fn evicts_by_duration() {
    let mut r = Ring::new(RingConfig {
        max_ms: 30_000,
        max_bytes: u64::MAX,
    });
    let mut dropped = 0;
    for i in 0..10 {
        dropped += r.push(e(i)).len();
    }
    assert!(r.len() <= 4);
    assert_eq!(dropped + r.len(), 10);
}

#[test]
fn evicts_by_bytes_but_keeps_newest() {
    let mut r = Ring::new(RingConfig {
        max_ms: u64::MAX,
        max_bytes: 250,
    });
    for i in 0..6 {
        let _ = r.push(e(i));
    }
    assert!(r.bytes() <= 250);
    assert_eq!(
        r.since(0).last().map(|x| x.id.clone()),
        Some("s5".to_owned())
    );
}

#[test]
fn since_returns_overlapping_entries() {
    let mut r = Ring::new(RingConfig {
        max_ms: u64::MAX,
        max_bytes: u64::MAX,
    });
    for i in 0..5 {
        let _ = r.push(e(i));
    }
    assert_eq!(r.since(25_000).len(), 3);
}

#[test]
fn single_oversized_entry_is_kept() {
    let mut r = Ring::new(RingConfig {
        max_ms: 1,
        max_bytes: 1,
    });
    assert!(r.push(e(0)).is_empty());
    assert_eq!(r.len(), 1);
}
