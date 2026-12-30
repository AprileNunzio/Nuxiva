use ed25519_dalek::SigningKey;
use solar_memory::{MemoryKey, MemoryLevel, MemoryText};

use super::*;

fn key() -> SigningKey {
    SigningKey::from_bytes(&[9; 32])
}

fn sample() -> CoordinatorState {
    let mut memory = solar_memory::MemoryStore::new();
    memory
        .put(
            MemoryLevel::User,
            &MemoryKey::parse("lingua").expect("chiave"),
            MemoryText::parse("italiano").expect("testo"),
            5,
        )
        .expect("put");
    CoordinatorState {
        memory,
        nodes: vec![
            NodeEntry {
                id: "pc-salotto".to_owned(),
                trusted: true,
            },
            NodeEntry {
                id: "esp-cucina".to_owned(),
                trusted: false,
            },
        ],
    }
}

#[test]
fn failover_keeps_memory_and_nodes() {
    let mut primary = Primary::new(key(), 0);
    let mut standby = Standby::new(key().verifying_key(), 1_000, 0);
    let state = sample();
    standby
        .apply(primary.publish(&state).expect("publish"), 10)
        .expect("apply");
    assert_eq!(standby.evaluate(5_000), Failover::ProposalPending);
    standby.approve("anna").expect("approva");
    let (epoch, restored) = promote_state(&mut standby).expect("promozione");
    assert_eq!(epoch, 1);
    assert_eq!(restored, state);
    assert_eq!(restored.memory.len(), 1);
    assert_eq!(restored.nodes.len(), 2);
}

#[test]
fn sequence_grows_and_stale_replica_is_refused() {
    let mut primary = Primary::new(key(), 0);
    let mut standby = Standby::new(key().verifying_key(), 1_000, 0);
    let first = primary.publish(&sample()).expect("1");
    let second = primary.publish(&sample()).expect("2");
    assert_eq!(primary.sequence(), 2);
    standby.apply(second, 1).expect("secondo");
    assert!(standby.apply(first, 2).is_err());
}

#[test]
fn decode_refuses_hostile_input() {
    assert!(CoordinatorState::decode(b"{").is_err());
    let mut bad = sample();
    bad.nodes[0].id = "../etc".to_owned();
    assert!(bad.encode().is_err());
    let mut many = sample();
    many.nodes = (0..300)
        .map(|n| NodeEntry {
            id: format!("nodo-{n:04}"),
            trusted: true,
        })
        .collect();
    assert!(many.encode().is_err());
    let raw = br#"{"memory":{"entries":[]},"nodes":[{"id":"X!","trusted":true}]}"#;
    assert!(CoordinatorState::decode(raw).is_err());
}

#[test]
fn promotion_without_replica_or_approval_fails() {
    let mut standby = Standby::new(key().verifying_key(), 1_000, 0);
    assert!(promote_state(&mut standby).is_err());
}
