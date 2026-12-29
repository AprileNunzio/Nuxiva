use ed25519_dalek::SigningKey;

use super::*;

fn primary() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn standby() -> Standby {
    Standby::new(primary().verifying_key(), 10_000, 0)
}

#[test]
fn failover_needs_silence_and_human_approval() {
    let mut s = standby();
    s.apply(
        Snapshot::create(&primary(), 0, 1, b"nodi:12".to_vec()).expect("snap"),
        1_000,
    )
    .expect("applica");
    assert_eq!(s.evaluate(5_000), Failover::PrimaryHealthy);
    assert!(s.promote().is_err());
    assert_eq!(s.evaluate(20_000), Failover::ProposalPending);
    assert!(s.promote().is_err());
    assert!(s.approve("").is_err());
    s.approve("anna").expect("approvazione");
    let (epoch, state) = s.promote().expect("promozione");
    assert_eq!(epoch, 1);
    assert_eq!(state, b"nodi:12".to_vec());
    assert_eq!(s.role(), Role::Primary);
}

#[test]
fn snapshots_are_signed_ordered_and_bounded() {
    let mut s = standby();
    let first = Snapshot::create(&primary(), 0, 1, b"a".to_vec()).expect("snap");
    s.apply(first.clone(), 1).expect("1");
    assert!(s.apply(first, 2).is_err());
    let rogue = SigningKey::from_bytes(&[1; 32]);
    assert!(
        s.apply(
            Snapshot::create(&rogue, 0, 2, b"x".to_vec()).expect("snap"),
            3
        )
        .is_err()
    );
    let mut tampered = Snapshot::create(&primary(), 0, 2, b"b".to_vec()).expect("snap");
    tampered.state = b"c".to_vec();
    assert!(s.apply(tampered, 3).is_err());
    assert!(Snapshot::create(&primary(), 0, 3, vec![0; 9 * 1024 * 1024]).is_err());
    s.apply(
        Snapshot::create(&primary(), 0, 2, b"b".to_vec()).expect("snap"),
        4,
    )
    .expect("2");
}

#[test]
fn old_primary_is_fenced_after_promotion() {
    let mut s = standby();
    s.apply(
        Snapshot::create(&primary(), 0, 1, b"a".to_vec()).expect("snap"),
        1,
    )
    .expect("1");
    assert_eq!(s.evaluate(50_000), Failover::ProposalPending);
    s.approve("anna").expect("ok");
    s.promote().expect("promozione");
    assert!(s.accepts_from_epoch(1));
    assert!(!s.accepts_from_epoch(0));
    assert!(
        s.apply(
            Snapshot::create(&primary(), 0, 9, b"z".to_vec()).expect("snap"),
            60_000
        )
        .is_err()
    );
}

#[test]
fn promotion_without_replica_is_refused() {
    let mut s = standby();
    assert_eq!(s.evaluate(50_000), Failover::ProposalPending);
    s.approve("anna").expect("ok");
    assert!(s.promote().is_err());
}

#[test]
fn a_fresh_snapshot_cancels_a_pending_proposal() {
    let mut s = standby();
    s.apply(
        Snapshot::create(&primary(), 0, 1, b"a".to_vec()).expect("snap"),
        1,
    )
    .expect("1");
    assert_eq!(s.evaluate(50_000), Failover::ProposalPending);
    s.apply(
        Snapshot::create(&primary(), 0, 2, b"b".to_vec()).expect("snap"),
        50_001,
    )
    .expect("2");
    assert_eq!(s.evaluate(50_002), Failover::PrimaryHealthy);
    assert!(s.approve("anna").is_err());
}
