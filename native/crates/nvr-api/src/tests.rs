use crate::*;

#[test]
fn roles_are_least_privilege() {
    assert!(allowed(Role::Viewer, Action::ViewLive, true));
    assert!(!allowed(Role::Viewer, Action::Ptz, true));
    assert!(!allowed(Role::Viewer, Action::ViewLive, false));
    assert!(allowed(Role::Operator, Action::SetArming, true));
    assert!(!allowed(Role::Operator, Action::Export, true));
    assert!(!allowed(Role::Operator, Action::ManageKeys, true));
    assert!(allowed(Role::Admin, Action::ManageKeys, false));
    assert!(allowed(Role::Agent, Action::Search, true));
    assert!(!allowed(Role::Agent, Action::ViewLive, true));
}

#[test]
fn mcp_requires_consent_and_blocks_private_rooms() {
    let mut g = Grants::default();
    assert_eq!(decide("nvr.status", false, &g), Decision::Allow);
    assert_eq!(decide("nvr.unknown", false, &g), Decision::Deny);
    assert_eq!(
        decide("nvr.events.search", false, &g),
        Decision::NeedConsent(Consent::Scope)
    );
    g.scopes.insert("nvr.events.search".to_owned());
    assert_eq!(decide("nvr.events.search", false, &g), Decision::Allow);
    assert_eq!(
        decide("nvr.clip.export", false, &g),
        Decision::NeedConsent(Consent::Always)
    );
    g.once.insert("nvr.live.look".to_owned());
    assert_eq!(decide("nvr.live.look", false, &g), Decision::Allow);
    assert_eq!(decide("nvr.live.look", true, &g), Decision::Deny);
}

#[test]
fn critical_tools_always_ask() {
    for t in crate::mcp::TOOLS
        .iter()
        .filter(|t| t.risk == Risk::Critical)
    {
        assert_eq!(t.consent, Consent::Always);
    }
}

#[test]
fn request_validation() {
    assert_eq!(validate_range("cam1", 0, 10, 5), Ok(()));
    assert_eq!(validate_range("../x", 0, 10, 5), Err(RequestError::Camera));
    assert_eq!(validate_range("cam1", 10, 10, 5), Err(RequestError::Range));
    assert_eq!(
        validate_range("cam1", 0, u64::MAX, 5),
        Err(RequestError::TooLarge)
    );
    assert_eq!(validate_range("cam1", 0, 10, 0), Err(RequestError::Limit));
}
