use ciborium::value::Value;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use sha2::{Digest, Sha256};
use solar_domain::{Entropy, SolarResult};

use crate::b64;
use crate::{RelyingParty, WebAuthn};

#[derive(Debug)]
struct Counter(std::sync::atomic::AtomicU8);

impl Entropy for Counter {
    fn fill(&self, buf: &mut [u8]) -> SolarResult<()> {
        let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        buf.fill(n.wrapping_add(1));
        Ok(())
    }
}

fn entropy() -> Counter {
    Counter(std::sync::atomic::AtomicU8::new(0))
}

const RP: &str = "solar.test";
const ORIGIN: &str = "https://solar.test:8181";

fn rp() -> RelyingParty {
    RelyingParty {
        id: RP.to_owned(),
        origin: ORIGIN.to_owned(),
        name: "Solar".to_owned(),
    }
}

fn client_data(kind: &str, challenge: &str, origin: &str) -> Vec<u8> {
    serde_json::json!({ "type": kind, "challenge": challenge, "origin": origin, "crossOrigin": false })
        .to_string()
        .into_bytes()
}

fn challenge_of(options: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(options).expect("json");
    v["publicKey"]["challenge"]
        .as_str()
        .expect("challenge")
        .to_owned()
}

fn auth_data(
    rp_id: &str,
    flags: u8,
    counter: u32,
    attested: Option<(&[u8], &SigningKey)>,
) -> Vec<u8> {
    let mut out = Sha256::digest(rp_id.as_bytes()).to_vec();
    out.push(flags);
    out.extend_from_slice(&counter.to_be_bytes());
    if let Some((id, key)) = attested {
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(&u16::try_from(id.len()).expect("len").to_be_bytes());
        out.extend_from_slice(id);
        let point = key.verifying_key().to_encoded_point(false);
        let cose = Value::Map(vec![
            (Value::Integer(1.into()), Value::Integer(2.into())),
            (Value::Integer(3.into()), Value::Integer((-7).into())),
            (Value::Integer((-1).into()), Value::Integer(1.into())),
            (
                Value::Integer((-2).into()),
                Value::Bytes(point.x().expect("x").to_vec()),
            ),
            (
                Value::Integer((-3).into()),
                Value::Bytes(point.y().expect("y").to_vec()),
            ),
        ]);
        ciborium::ser::into_writer(&cose, &mut out).expect("cbor");
    }
    out
}

fn attestation(auth: Vec<u8>, fmt: &str) -> Vec<u8> {
    let object = Value::Map(vec![
        (Value::Text("fmt".into()), Value::Text(fmt.into())),
        (Value::Text("attStmt".into()), Value::Map(vec![])),
        (Value::Text("authData".into()), Value::Bytes(auth)),
    ]);
    let mut out = Vec::new();
    ciborium::ser::into_writer(&object, &mut out).expect("cbor");
    out
}

fn register_body(
    challenge: &str,
    key: &SigningKey,
    id: &[u8],
    origin: &str,
    fmt: &str,
    flags: u8,
) -> Vec<u8> {
    serde_json::json!({
        "id": b64::encode(id),
        "clientDataJSON": b64::encode(&client_data("webauthn.create", challenge, origin)),
        "attestationObject": b64::encode(&attestation(auth_data(RP, flags, 0, Some((id, key))), fmt)),
    })
    .to_string()
    .into_bytes()
}

fn login_body(challenge: &str, key: &SigningKey, id: &[u8], counter: u32, origin: &str) -> Vec<u8> {
    let auth = auth_data(RP, 0x05, counter, None);
    let client = client_data("webauthn.get", challenge, origin);
    let mut message = auth.clone();
    message.extend_from_slice(&Sha256::digest(&client));
    let signature: Signature = key.sign(&message);
    serde_json::json!({
        "id": b64::encode(id),
        "clientDataJSON": b64::encode(&client),
        "authenticatorData": b64::encode(&auth),
        "signature": b64::encode(signature.to_der().as_bytes()),
    })
    .to_string()
    .into_bytes()
}

fn key() -> SigningKey {
    SigningKey::from_bytes((&[7u8; 32]).into()).expect("key")
}

fn enrolled() -> (WebAuthn, Counter) {
    let e = entropy();
    let mut w = WebAuthn::new(rp(), Vec::new());
    let c = challenge_of(&w.begin_register("u1", "Admin", &e, 0).expect("begin"));
    w.finish_register(
        &register_body(&c, &key(), b"cred-1", ORIGIN, "none", 0x45),
        1,
    )
    .expect("register");
    (w, e)
}

#[test]
fn register_then_login_roundtrip() {
    let (mut w, e) = enrolled();
    assert!(w.enrolled());
    let c = challenge_of(&w.begin_login(&e, 10).expect("begin"));
    let credential = w
        .finish_login(&login_body(&c, &key(), b"cred-1", 1, ORIGIN), 11)
        .expect("login");
    assert_eq!(credential.sign_count, 1);
}

#[test]
fn challenge_is_single_use_and_expires() {
    let (mut w, e) = enrolled();
    let c = challenge_of(&w.begin_login(&e, 10).expect("begin"));
    let body = login_body(&c, &key(), b"cred-1", 1, ORIGIN);
    assert!(w.finish_login(&body, 11).is_ok());
    assert!(w.finish_login(&body, 12).is_err());
    let c2 = challenge_of(&w.begin_login(&e, 20).expect("begin"));
    assert!(
        w.finish_login(&login_body(&c2, &key(), b"cred-1", 2, ORIGIN), 20 + 121_000)
            .is_err()
    );
}

#[test]
fn rejects_wrong_origin_signature_counter_and_credential() {
    let (mut w, e) = enrolled();
    let c = challenge_of(&w.begin_login(&e, 10).expect("begin"));
    assert!(
        w.finish_login(
            &login_body(&c, &key(), b"cred-1", 1, "https://evil.test"),
            11
        )
        .is_err()
    );
    let c = challenge_of(&w.begin_login(&e, 12).expect("begin"));
    let other = SigningKey::from_bytes((&[9u8; 32]).into()).expect("key");
    assert!(
        w.finish_login(&login_body(&c, &other, b"cred-1", 1, ORIGIN), 13)
            .is_err()
    );
    let c = challenge_of(&w.begin_login(&e, 14).expect("begin"));
    assert!(
        w.finish_login(&login_body(&c, &key(), b"unknown", 1, ORIGIN), 15)
            .is_err()
    );
    let c = challenge_of(&w.begin_login(&e, 16).expect("begin"));
    assert!(
        w.finish_login(&login_body(&c, &key(), b"cred-1", 1, ORIGIN), 17)
            .is_ok()
    );
    let c = challenge_of(&w.begin_login(&e, 18).expect("begin"));
    assert!(
        w.finish_login(&login_body(&c, &key(), b"cred-1", 1, ORIGIN), 19)
            .is_err()
    );
}

#[test]
fn registration_rejects_bad_input() {
    let e = entropy();
    let mut w = WebAuthn::new(rp(), Vec::new());
    let c = challenge_of(&w.begin_register("u1", "Admin", &e, 0).expect("begin"));
    assert!(
        w.finish_register(
            &register_body(&c, &key(), b"a", "https://evil.test", "none", 0x45),
            1
        )
        .is_err()
    );
    let c = challenge_of(&w.begin_register("u1", "Admin", &e, 2).expect("begin"));
    assert!(
        w.finish_register(&register_body(&c, &key(), b"a", ORIGIN, "packed", 0x45), 3)
            .is_err()
    );
    let c = challenge_of(&w.begin_register("u1", "Admin", &e, 4).expect("begin"));
    assert!(
        w.finish_register(&register_body(&c, &key(), b"a", ORIGIN, "none", 0x41), 5)
            .is_err()
    );
    assert!(w.finish_register(b"{}", 6).is_err());
    assert!(
        w.finish_register(
            &register_body("sconosciuta", &key(), b"a", ORIGIN, "none", 0x45),
            7
        )
        .is_err()
    );
    assert!(!w.enrolled());
}

#[test]
fn login_needs_enrollment_and_credentials_roundtrip_storage() {
    let e = entropy();
    let mut empty = WebAuthn::new(rp(), Vec::new());
    assert!(empty.begin_login(&e, 0).is_err());
    let (w, _) = enrolled();
    let stored: Vec<_> = w
        .credentials()
        .iter()
        .map(crate::Credential::to_stored)
        .collect();
    let back = crate::Credential::from_stored(stored.first().expect("one")).expect("decode");
    assert_eq!(&back, w.credentials().first().expect("one"));
}

#[test]
fn credentials_belong_to_their_user() {
    let (mut w, e) = enrolled();
    assert_eq!(w.devices("u1"), 1);
    assert_eq!(w.devices("u2"), 0);
    let c = challenge_of(&w.begin_login(&e, 10).expect("begin"));
    let user = w
        .finish_login(&login_body(&c, &key(), b"cred-1", 1, ORIGIN), 11)
        .expect("login")
        .user
        .clone();
    assert_eq!(user, "u1");
    w.forget(b"cred-1");
    assert_eq!(w.devices("u1"), 0);
}
