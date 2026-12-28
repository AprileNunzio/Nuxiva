use crate::*;

#[test]
fn topics_reject_bad_ids() {
    assert_eq!(
        event_topic("cam1", "person").as_deref(),
        Some("nuxiva/nvr/cam1/event/person")
    );
    assert!(event_topic("../x", "person").is_none());
    assert!(state_topic("a/b").is_none());
    let (t, body) = discovery_payload("cam1", "person", "Ingresso\n").unwrap_or_default();
    assert!(t.starts_with("homeassistant/binary_sensor/"));
    assert!(body.contains("nuxiva_nvr_cam1_person") && !body.contains('\n'));
}

#[test]
fn signature_verifies_once_and_rejects_stale_or_forged() {
    let sig = sign(b"k", 1000, b"body").unwrap_or_default();
    let mut replay = Replay::default();
    assert_eq!(
        verify(b"k", 1000, b"body", &sig, 1010, 60, &mut replay),
        Ok(())
    );
    assert_eq!(
        verify(b"k", 1000, b"body", &sig, 1010, 60, &mut replay),
        Err(SignError::Replayed)
    );
    let mut fresh = Replay::default();
    assert_eq!(
        verify(b"k", 1000, b"body", &sig, 2000, 60, &mut fresh),
        Err(SignError::Stale)
    );
    assert_eq!(
        verify(b"k", 1000, b"other", &sig, 1000, 60, &mut fresh),
        Err(SignError::Signature)
    );
    assert_eq!(
        verify(b"x", 1000, b"body", &sig, 1000, 60, &mut fresh),
        Err(SignError::Signature)
    );
}

#[test]
fn throttle_applies_cooldown() {
    let mut t = Throttle::new();
    assert!(t.allow("cam1:person", 0, 1000));
    assert!(!t.allow("cam1:person", 500, 1000));
    assert!(t.allow("cam1:person", 1500, 1000));
    assert!(t.allow("cam2:person", 500, 1000));
}

#[test]
fn destinations_are_allowlisted_https_only() {
    let allowed = vec!["hooks.example.org".to_owned()];
    assert_eq!(
        validate_destination("https://hooks.example.org/x", &allowed),
        Ok(())
    );
    assert_eq!(
        validate_destination("http://hooks.example.org/x", &allowed),
        Err(DestError::Scheme)
    );
    assert_eq!(
        validate_destination("https://evil.org/x", &allowed),
        Err(DestError::NotAllowed)
    );
    assert_eq!(
        validate_destination("https://hooks.example.org@evil.org/", &allowed),
        Err(DestError::Host)
    );
    assert_eq!(
        validate_destination("https://127.0.0.1/", &allowed),
        Err(DestError::NotAllowed)
    );
}
