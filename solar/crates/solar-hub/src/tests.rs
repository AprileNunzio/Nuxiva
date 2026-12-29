use super::*;

fn conn(service: &str, account: &str, granted: Level) -> Connection {
    Connection {
        service: service.to_owned(),
        account: account.to_owned(),
        granted,
    }
}

fn call(account: &str, needs: Level, consent: bool) -> ToolCall<'_> {
    ToolCall {
        service: "posta",
        account,
        tool: "invia",
        needs,
        consent,
    }
}

#[test]
fn multiple_accounts_have_separate_levels() {
    let mut hub = Hub::new();
    hub.connect(conn("posta", "lavoro", Level::Write), 1)
        .expect("c");
    hub.connect(conn("posta", "privato", Level::Read), 2)
        .expect("c");
    assert!(
        hub.connect(conn("posta", "lavoro", Level::Admin), 3)
            .is_err()
    );
    assert_eq!(
        hub.authorize(&call("lavoro", Level::Read, false), 4)
            .expect("a"),
        Verdict::Allowed
    );
    assert!(
        hub.authorize(&call("privato", Level::Write, true), 5)
            .is_err()
    );
}

#[test]
fn writes_need_per_call_consent() {
    let mut hub = Hub::new();
    hub.connect(conn("posta", "lavoro", Level::Admin), 1)
        .expect("c");
    assert_eq!(
        hub.authorize(&call("lavoro", Level::Write, false), 2)
            .expect("a"),
        Verdict::NeedsConsent
    );
    assert_eq!(
        hub.authorize(&call("lavoro", Level::Write, true), 3)
            .expect("a"),
        Verdict::Allowed
    );
}

#[test]
fn unknown_connection_and_bad_identifiers_fail() {
    let mut hub = Hub::new();
    assert!(hub.authorize(&call("x", Level::Read, false), 1).is_err());
    assert!(hub.connect(conn("Po sta", "a", Level::Read), 1).is_err());
}

#[test]
fn audit_chain_detects_tampering() {
    let mut hub = Hub::new();
    hub.connect(conn("posta", "lavoro", Level::Read), 1)
        .expect("c");
    hub.authorize(&call("lavoro", Level::Read, false), 2)
        .expect("a");
    let mut log = hub.audit().clone();
    assert!(log.verify().is_ok());
    assert_eq!(log.entries().len(), 2);
    log.tamper_for_test(0, "connect:altro:x");
    assert!(log.verify().is_err());
}

#[test]
fn skill_signature_verified() {
    let root = TrustRoot::new([7; 32]);
    let package = root.sign(b"competenza");
    assert!(root.verify(&package).is_ok());
    assert!(TrustRoot::new([8; 32]).verify(&package).is_err());
    let mut forged = package;
    forged.content.push(b'!');
    assert!(root.verify(&forged).is_err());
}
