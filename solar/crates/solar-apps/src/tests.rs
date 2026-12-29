use ed25519_dalek::SigningKey;

use crate::*;

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn manifest(id: &str, version: Version, caps: &[&str]) -> AppManifest {
    AppManifest {
        id: id.to_owned(),
        name_key: format!("apps.{id}"),
        version,
        kind: AppKind::Service,
        capabilities: caps.iter().map(|c| (*c).to_owned()).collect(),
    }
}

fn registry() -> Registry {
    Registry::new(key(1).verifying_key())
}

fn caps(list: &[&str]) -> Vec<String> {
    list.iter().map(|c| (*c).to_owned()).collect()
}

#[test]
fn install_requires_trusted_signature_and_exact_approval() {
    let mut r = registry();
    let good = manifest("app.a", Version(1, 0, 0), &["net.lan"])
        .sign(&key(1))
        .expect("sign");
    let forged = manifest("app.b", Version(1, 0, 0), &[])
        .sign(&key(2))
        .expect("sign");
    assert!(r.install(&forged, &[]).is_err());
    assert!(r.install(&good, &[]).is_err());
    assert!(r.install(&good, &caps(&["net.lan", "fs.write"])).is_err());
    assert!(r.install(&good, &caps(&["net.lan"])).is_ok());
    assert!(r.install(&good, &caps(&["net.lan"])).is_err());
    assert!(!r.is_running("app.a"));
}

#[test]
fn tampered_manifest_fails_verification() {
    let mut signed = manifest("app.a", Version(1, 0, 0), &[])
        .sign(&key(1))
        .expect("sign");
    signed.manifest.capabilities.push("fs.write".to_owned());
    assert!(signed.verify(&key(1).verifying_key()).is_err());
}

#[test]
fn lifecycle_start_stop_remove() {
    let mut r = registry();
    let signed = manifest("app.a", Version(1, 0, 0), &[])
        .sign(&key(1))
        .expect("sign");
    r.install(&signed, &[]).expect("install");
    r.start("app.a").expect("start");
    assert!(r.is_running("app.a"));
    r.stop("app.a").expect("stop");
    assert!(!r.is_running("app.a"));
    assert!(r.start("missing").is_err());
    r.remove("app.a").expect("remove");
    assert!(r.list().is_empty());
}

#[test]
fn update_is_monotonic_with_restore_point() {
    let mut r = registry();
    let v1 = manifest("app.a", Version(1, 0, 0), &[])
        .sign(&key(1))
        .expect("sign");
    let v2 = manifest("app.a", Version(1, 1, 0), &[])
        .sign(&key(1))
        .expect("sign");
    r.install(&v1, &[]).expect("install");
    r.update(&v2, &[]).expect("update");
    assert!(r.update(&v1, &[]).is_err());
    assert!(r.update(&v2, &[]).is_err());
    assert_eq!(r.list()[0].restore_point.as_deref(), Some("1.0.0"));
    r.restore("app.a").expect("restore");
    assert_eq!(r.list()[0].version, "1.0.0");
    assert!(r.restore("app.a").is_err());
    let v3 = manifest("app.a", Version(1, 1, 0), &[])
        .sign(&key(1))
        .expect("sign");
    assert!(r.update(&v3, &[]).is_err());
}

#[test]
fn update_cannot_widen_capabilities_without_approval() {
    let mut r = registry();
    let v1 = manifest("app.a", Version(1, 0, 0), &["net.lan"])
        .sign(&key(1))
        .expect("sign");
    let v2 = manifest("app.a", Version(2, 0, 0), &["net.lan", "fs.write"])
        .sign(&key(1))
        .expect("sign");
    r.install(&v1, &caps(&["net.lan"])).expect("install");
    assert!(r.update(&v2, &[]).is_err());
    assert!(r.update(&v2, &caps(&["net.lan", "fs.write"])).is_ok());
}

#[test]
fn builtin_apps_cannot_be_updated_or_removed() {
    let mut r = registry();
    r.install_builtin(
        manifest("solar.core", Version(0, 1, 0), &[]),
        AppState::Running,
    )
    .expect("builtin");
    assert!(r.remove("solar.core").is_err());
    let v2 = manifest("solar.core", Version(0, 2, 0), &[])
        .sign(&key(1))
        .expect("sign");
    assert!(r.update(&v2, &[]).is_err());
    assert!(r.is_running("solar.core"));
}

#[test]
fn rejects_bad_ids_and_versions() {
    assert!(
        manifest("Maiuscolo", Version(1, 0, 0), &[])
            .sign(&key(1))
            .is_err()
    );
    assert!(
        manifest("ok", Version(1, 0, 0), &["BAD CAP"])
            .sign(&key(1))
            .is_err()
    );
    assert!(Version::parse("1.2").is_err());
    assert!(Version::parse("1.2.3.4").is_err());
    assert_eq!(Version::parse("1.2.3").expect("v"), Version(1, 2, 3));
}
