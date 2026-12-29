use std::collections::BTreeSet;

use ed25519_dalek::SigningKey;
use solar_domain::{Entropy, SolarResult};
use solar_node::sim::{SimNode, SimSpec};
use solar_node::{
    CapabilityId, DataClass, Envelope, MessageKind, NodeId, ParamValue, Power, Role as NodeRole,
    SemVer,
};

use super::*;

#[derive(Debug)]
struct Seeded(u8);

impl Entropy for Seeded {
    fn fill(&self, buf: &mut [u8]) -> SolarResult<()> {
        for (index, byte) in buf.iter_mut().enumerate() {
            *byte = self
                .0
                .wrapping_add(u8::try_from(index % 251).unwrap_or(0))
                .wrapping_mul(31)
                .wrapping_add(7);
        }
        Ok(())
    }
}

#[derive(Debug)]
struct Failing;

impl Entropy for Failing {
    fn fill(&self, _: &mut [u8]) -> SolarResult<()> {
        Err(solar_domain::SolarError::crypto(
            "solar.error.pairing.entropy",
        ))
    }
}

fn sim(seed: u8) -> SimNode {
    SimNode::build(&SimSpec {
        seed: [seed; 32],
        device_class: "mcu".to_owned(),
        cpu_cores: 1,
        ram_kib: 320,
        power: Power::Mains,
        roles: vec![NodeRole::Sensor],
        capabilities: vec![(
            "sensor.light".to_owned(),
            Vec::<(String, ParamValue)>::new(),
        )],
    })
    .expect("nodo")
}

fn cap(id: &str) -> CapabilityId {
    CapabilityId::parse(id).expect("id")
}

fn paired() -> (SessionKey, SessionKey, NodeId, NodeId) {
    let node = sim(1);
    let coord = sim(2);
    let code = PairingCode::generate(&Seeded(9)).expect("codice");
    let a = start(Role::Node, &code, &node.id(), &coord.id(), &Seeded(3)).expect("a");
    let b = start(
        Role::Coordinator,
        &code,
        &node.id(),
        &coord.id(),
        &Seeded(4),
    )
    .expect("b");
    let (msg_a, msg_b) = (a.message().to_vec(), b.message().to_vec());
    let (ka, ta) = a.finish(&msg_b).expect("fine a");
    let (kb, tb) = b.finish(&msg_a).expect("fine b");
    assert_eq!(ta, tb);
    assert!(kb.check(Role::Node, &ta, &ka.tag(Role::Node, &ta)));
    (ka, kb, node.id(), coord.id())
}

#[test]
fn matching_code_yields_confirmed_shared_key() {
    let (ka, kb, _, _) = paired();
    assert_eq!(ka, kb);
}

#[test]
fn wrong_code_is_detected_by_confirmation() {
    let node = sim(1);
    let coord = sim(2);
    let good = PairingCode::parse("1234-5678").expect("codice");
    let bad = PairingCode::parse("1234-5679").expect("codice");
    let a = start(Role::Node, &bad, &node.id(), &coord.id(), &Seeded(3)).expect("a");
    let b = start(
        Role::Coordinator,
        &good,
        &node.id(),
        &coord.id(),
        &Seeded(4),
    )
    .expect("b");
    let (msg_a, msg_b) = (a.message().to_vec(), b.message().to_vec());
    let (ka, ta) = a.finish(&msg_b).expect("fine a");
    let (kb, tb) = b.finish(&msg_a).expect("fine b");
    assert_ne!(ka, kb);
    assert!(!kb.check(Role::Node, &tb, &ka.tag(Role::Node, &ta)));
}

#[test]
fn code_format_and_entropy_failures() {
    assert!(PairingCode::parse("12345").is_err());
    assert!(PairingCode::parse("1234567a").is_err());
    assert!(PairingCode::generate(&Failing).is_err());
    let node = sim(1);
    let coord = sim(2);
    let code = PairingCode::parse("00000000").expect("codice");
    assert!(start(Role::Node, &code, &node.id(), &coord.id(), &Failing).is_err());
    let state = start(Role::Node, &code, &node.id(), &coord.id(), &Seeded(1)).expect("stato");
    assert!(state.finish(&[]).is_err());
}

#[test]
fn window_needs_presence_expires_and_locks() {
    assert!(PairingWindow::open(0, false).is_err());
    let mut window = PairingWindow::open(0, true).expect("finestra");
    for _ in 0..MAX_ATTEMPTS {
        assert!(window.attempt(1_000).is_ok());
    }
    assert!(window.attempt(1_001).is_err());
    let mut late = PairingWindow::open(0, true).expect("finestra");
    assert!(late.attempt(WINDOW_MS + 1).is_err());
    assert_eq!(late.attempts_left(), 0);
}

#[test]
fn certificate_lifecycle() {
    let authority = SigningKey::from_bytes(&[9; 32]);
    let node_key = SigningKey::from_bytes(&[1; 32]);
    let scopes: BTreeSet<_> = [cap("sensor.light")].into_iter().collect();
    let store = RevocationStore::new();
    let cert = NodeCertificate::issue(
        &authority,
        1,
        &node_key.verifying_key(),
        scopes.clone(),
        1_000,
        60_000,
    )
    .expect("cert");
    assert!(
        cert.verify(&authority.verifying_key(), 2_000, &store)
            .is_ok()
    );
    assert!(cert.allows(&cap("sensor.light")));
    assert!(!cert.allows(&cap("audio.capture")));
    assert!(
        cert.verify(&authority.verifying_key(), 70_000, &store)
            .is_err()
    );
    assert!(
        cert.verify(&authority.verifying_key(), 500, &store)
            .is_err()
    );
    let other = SigningKey::from_bytes(&[8; 32]);
    assert!(cert.verify(&other.verifying_key(), 2_000, &store).is_err());
    let mut widened = cert.clone();
    widened.scopes.insert(cap("actuator.lock"));
    assert!(
        widened
            .verify(&authority.verifying_key(), 2_000, &store)
            .is_err()
    );
    assert!(
        NodeCertificate::issue(
            &authority,
            2,
            &node_key.verifying_key(),
            scopes,
            0,
            MAX_VALIDITY_MS + 1
        )
        .is_err()
    );
}

#[test]
fn renewal_needs_proof_of_possession() {
    let authority = SigningKey::from_bytes(&[9; 32]);
    let node_key = SigningKey::from_bytes(&[1; 32]);
    let store = RevocationStore::new();
    let cert = NodeCertificate::issue(
        &authority,
        1,
        &node_key.verifying_key(),
        BTreeSet::new(),
        0,
        60_000,
    )
    .expect("cert");
    let challenge = [4u8; 32];
    let proof = renewal_proof(&node_key, 1, &challenge);
    let request = RenewalRequest {
        new_serial: 2,
        challenge,
        proof,
        now_ms: 10_000,
        validity_ms: 60_000,
    };
    let renewed = cert.renew(&authority, &request, &store).expect("rinnovo");
    assert_eq!(renewed.serial, 2);
    let thief = SigningKey::from_bytes(&[2; 32]);
    let forged = RenewalRequest {
        proof: renewal_proof(&thief, 1, &challenge),
        ..request
    };
    assert!(cert.renew(&authority, &forged, &store).is_err());
    let wrong = RenewalRequest {
        challenge: [5u8; 32],
        ..request
    };
    assert!(cert.renew(&authority, &wrong, &store).is_err());
}

#[test]
fn revocation_is_signed_monotonic_and_effective() {
    let authority = SigningKey::from_bytes(&[9; 32]);
    let node_key = SigningKey::from_bytes(&[1; 32]);
    let mut store = RevocationStore::new();
    let cert = NodeCertificate::issue(
        &authority,
        7,
        &node_key.verifying_key(),
        BTreeSet::new(),
        0,
        60_000,
    )
    .expect("cert");
    let list = RevocationList::sign(&authority, 1, [7].into_iter().collect(), BTreeSet::new())
        .expect("lista");
    store
        .apply(&list, &authority.verifying_key())
        .expect("applica");
    assert!(cert.verify(&authority.verifying_key(), 10, &store).is_err());
    assert!(store.apply(&list, &authority.verifying_key()).is_err());
    let shrunk =
        RevocationList::sign(&authority, 2, BTreeSet::new(), BTreeSet::new()).expect("lista");
    assert!(store.apply(&shrunk, &authority.verifying_key()).is_err());
    let rogue = SigningKey::from_bytes(&[3; 32]);
    let fake = RevocationList::sign(&rogue, 5, BTreeSet::new(), BTreeSet::new()).expect("lista");
    assert!(store.apply(&fake, &authority.verifying_key()).is_err());
    let by_node = RevocationList::sign(
        &authority,
        3,
        [7].into_iter().collect(),
        [NodeId::from_public_key(
            &node_key.verifying_key().to_bytes(),
        )]
        .into_iter()
        .collect(),
    )
    .expect("lista");
    store
        .apply(&by_node, &authority.verifying_key())
        .expect("applica");
    assert_eq!(store.version(), 3);
}

#[test]
fn replay_window_semantics() {
    let mut guard = ReplayGuard::default();
    assert!(guard.accept(10).is_ok());
    assert!(guard.accept(10).is_err());
    assert!(guard.accept(12).is_ok());
    assert!(guard.accept(11).is_ok());
    assert!(guard.accept(11).is_err());
    assert!(guard.accept(200).is_ok());
    assert!(guard.accept(12).is_err());
    assert!(guard.accept(199).is_ok());
}

fn message(from: NodeId, to: NodeId, counter: u64) -> Envelope {
    Envelope {
        major: 1,
        id: counter,
        correlation: None,
        from,
        to,
        expires_ms: 10_000,
        counter,
        class: DataClass::Personal,
        kind: MessageKind::Heartbeat,
        body: std::iter::once(("load".to_owned(), ParamValue::Int(5))).collect(),
    }
}

#[test]
fn sealed_channel_authenticates_and_blocks_replay() {
    let (ka, kb, node, coord) = paired();
    let sender = Channel::new(&ka, Role::Node, node, coord);
    let mut receiver = Channel::new(&kb, Role::Coordinator, coord, node);
    let sealed = sender.seal(&message(node, coord, 1)).expect("seal");
    assert!(receiver.open(&sealed, 100).is_ok());
    assert!(receiver.open(&sealed, 100).is_err());
    let mut tampered = sender.seal(&message(node, coord, 2)).expect("seal");
    if let Some(byte) = tampered.bytes.last_mut() {
        *byte ^= 1;
    }
    assert!(receiver.open(&tampered, 100).is_err());
    let expired = sender.seal(&message(node, coord, 3)).expect("seal");
    assert!(receiver.open(&expired, 20_000).is_err());
    assert!(sender.seal(&message(coord, node, 4)).is_err());
}

#[test]
fn reflected_messages_are_rejected() {
    let (ka, kb, node, coord) = paired();
    let node_side = Channel::new(&ka, Role::Node, node, coord);
    let mut node_listener = Channel::new(&ka, Role::Node, node, coord);
    let _ = kb;
    let sealed = node_side.seal(&message(node, coord, 1)).expect("seal");
    assert!(node_listener.open(&sealed, 100).is_err());
}

#[test]
fn updates_are_signed_hashed_and_anti_rollback() {
    let authority = SigningKey::from_bytes(&[9; 32]);
    let image = b"firmware-image";
    let update = SignedUpdate::sign(&authority, "node-fw", SemVer::new(1, 2, 0), image);
    let key = authority.verifying_key();
    assert!(
        update
            .accept(&key, "node-fw", SemVer::new(1, 1, 0), image)
            .is_ok()
    );
    assert!(
        update
            .accept(&key, "node-fw", SemVer::new(1, 2, 0), image)
            .is_err()
    );
    assert!(
        update
            .accept(&key, "node-fw", SemVer::new(2, 0, 0), image)
            .is_err()
    );
    assert!(
        update
            .accept(&key, "other", SemVer::new(1, 1, 0), image)
            .is_err()
    );
    assert!(
        update
            .accept(&key, "node-fw", SemVer::new(1, 1, 0), b"changed")
            .is_err()
    );
    let rogue = SigningKey::from_bytes(&[4; 32]);
    let unsigned = SignedUpdate::sign(&rogue, "node-fw", SemVer::new(1, 2, 0), image);
    assert!(
        unsigned
            .accept(&key, "node-fw", SemVer::new(1, 1, 0), image)
            .is_err()
    );
}
