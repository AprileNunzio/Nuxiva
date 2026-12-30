use std::fmt::Write;

use ed25519_dalek::SigningKey;

use crate::*;

fn manifest() -> Manifest {
    Manifest {
        v: 1,
        camera: "cam1".to_owned(),
        from_ms: 0,
        to_ms: 10,
        created_ms: 20,
        software: "5.8.35".to_owned(),
        segments: Vec::new(),
        custody: vec![CustodyEntry {
            at_ms: 20,
            actor: "admin".to_owned(),
            action: "export".to_owned(),
        }],
    }
}

fn segs() -> Vec<(String, Vec<u8>)> {
    vec![
        ("s1".to_owned(), b"uno".to_vec()),
        ("s2".to_owned(), b"due".to_vec()),
    ]
}

#[test]
fn package_verifies_offline() {
    let key = SigningKey::from_bytes(&[5u8; 32]);
    let p = build(manifest(), &segs(), &key).unwrap_or_else(|_| unreachable!());
    let m = verify(&p, &key.verifying_key(), &segs()).unwrap_or_else(|_| unreachable!());
    assert_eq!(m.segments.len(), 2);
}

#[test]
fn tampered_segment_or_manifest_is_detected() {
    let key = SigningKey::from_bytes(&[5u8; 32]);
    let p = build(manifest(), &segs(), &key).unwrap_or_else(|_| unreachable!());
    let mut bad = segs();
    if let Some(s) = bad.first_mut() {
        s.1 = b"xxx".to_vec();
    }
    assert_eq!(
        verify(&p, &key.verifying_key(), &bad),
        Err(ExportError::Segment)
    );
    assert_eq!(
        verify(
            &p,
            &key.verifying_key(),
            &segs().into_iter().take(1).collect::<Vec<_>>()
        ),
        Err(ExportError::Missing)
    );
    let mut forged = p.clone();
    if let Some(b) = forged.manifest_json.first_mut() {
        *b = b' ';
    }
    assert_eq!(
        verify(&forged, &key.verifying_key(), &segs()),
        Err(ExportError::Signature)
    );
    let other = SigningKey::from_bytes(&[6u8; 32]);
    assert_eq!(
        verify(&p, &other.verifying_key(), &segs()),
        Err(ExportError::Signature)
    );
}

#[test]
fn empty_export_refused() {
    let key = SigningKey::from_bytes(&[5u8; 32]);
    assert_eq!(build(manifest(), &[], &key), Err(ExportError::Segment));
}

#[test]
fn directory_bundle_verifies_and_detects_tampering() {
    let key = SigningKey::from_bytes(&[5u8; 32]);
    let p = build(manifest(), &segs(), &key).unwrap_or_else(|_| unreachable!());
    let dir = std::env::temp_dir().join(format!("nvr-export-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(dir.join("segments")).is_ok());
    assert!(std::fs::write(dir.join("manifest.json"), &p.manifest_json).is_ok());
    assert!(std::fs::write(dir.join("manifest.sig"), p.signature).is_ok());
    for (id, data) in segs() {
        assert!(std::fs::write(dir.join("segments").join(id), data).is_ok());
    }
    let public = key.verifying_key();
    assert!(bundle::verify_dir(&dir, &public).is_ok());
    assert!(std::fs::write(dir.join("segments").join("s1"), b"zzz").is_ok());
    assert_eq!(bundle::verify_dir(&dir, &public), Err(ExportError::Segment));
    let mut hex = String::new();
    for b in public.to_bytes() {
        let _ = write!(hex, "{b:02x}");
    }
    assert_eq!(bundle::parse_public_key(&hex), Ok(public));
    assert!(bundle::parse_public_key("zz").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
