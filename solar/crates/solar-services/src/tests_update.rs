use crate::update::installer::{install, rollback};
use crate::update::package::{PRODUCT, build, generate_keypair, open, parse_version};

fn keys() -> (Vec<u8>, Vec<u8>) {
    generate_keypair().expect("keys")
}

#[test]
fn a_signed_newer_package_opens_and_exposes_the_payload() {
    let (secret, public) = keys();
    let package = build(&secret, "0.2.0", b"binary-bytes", 5).expect("build");
    let (manifest, payload) = open(&package, &public, "0.1.0").expect("open");
    assert_eq!(
        (manifest.version.as_str(), payload),
        ("0.2.0", &b"binary-bytes"[..])
    );
    assert_eq!(manifest.product, PRODUCT);
}

#[test]
fn forged_altered_foreign_and_downgrade_packages_are_refused() {
    let (secret, public) = keys();
    let (other_secret, _) = keys();
    let package = build(&secret, "0.2.0", b"binary-bytes", 5).expect("build");
    let foreign = build(&other_secret, "0.2.0", b"binary-bytes", 5).expect("build");
    assert!(open(&foreign, &public, "0.1.0").is_err());
    for index in 0..package.len() {
        let mut mutated = package.clone();
        mutated[index] ^= 1;
        assert!(open(&mutated, &public, "0.1.0").is_err(), "byte {index}");
    }
    assert!(open(&package[..package.len() - 1], &public, "0.1.0").is_err());
    assert!(open(&package, &public, "0.2.0").is_err());
    assert!(open(&package, &public, "0.3.0").is_err());
    assert!(open(&[], &public, "0.1.0").is_err());
    assert!(open(b"NSRP1\n\xff\xff\xff\xff", &public, "0.1.0").is_err());
    assert!(build(&secret, "latest", b"x", 1).is_err());
    assert!(build(&secret, "0.2.0", b"", 1).is_err());
}

#[test]
fn versions_compare_numerically() {
    assert!(parse_version("0.10.0") > parse_version("0.9.9"));
    assert_eq!(parse_version("1.2"), None);
    assert_eq!(parse_version("1.2.3.4"), None);
    assert_eq!(parse_version("a.b.c"), None);
}

#[test]
fn install_keeps_the_previous_binary_and_rollback_restores_it() {
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join(PRODUCT), b"old").expect("write");
    install(dir.path(), b"new").expect("install");
    assert_eq!(std::fs::read(dir.path().join(PRODUCT)).expect("r"), b"new");
    assert_eq!(
        std::fs::read(dir.path().join(format!("{PRODUCT}.prev"))).expect("r"),
        b"old"
    );
    rollback(dir.path()).expect("rollback");
    assert_eq!(std::fs::read(dir.path().join(PRODUCT)).expect("r"), b"old");
    let empty = tempfile::tempdir().expect("tmp");
    assert!(rollback(empty.path()).is_err());
}
