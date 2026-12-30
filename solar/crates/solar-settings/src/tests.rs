use super::*;

fn def(id: &str, kind: Kind, default: Value, scope: Scope) -> SettingDef {
    SettingDef {
        id: id.to_owned(),
        kind,
        default,
        scope,
        risk: Risk::Low,
        capability: None,
    }
}

fn store() -> Settings {
    let mut s = Settings::new();
    s.register(def(
        "ui.theme",
        Kind::Choice {
            options: vec!["chiaro".into(), "scuro".into()],
        },
        Value::Text("chiaro".into()),
        Scope::User,
    ))
    .expect("theme");
    let mut net = def(
        "net.port",
        Kind::Int {
            min: 1024,
            max: 65535,
        },
        Value::Int(8080),
        Scope::Machine,
    );
    net.risk = Risk::High;
    net.capability = Some("net.manage".into());
    s.register(net).expect("port");
    s
}

#[test]
fn returns_defaults_and_stores_per_user() {
    let mut s = store();
    assert_eq!(
        s.get("ui.theme", Some("anna")).expect("get"),
        Value::Text("chiaro".into())
    );
    s.set(
        "ui.theme",
        Some("anna"),
        Value::Text("scuro".into()),
        "anna",
        &[],
        1,
    )
    .expect("set");
    assert_eq!(
        s.get("ui.theme", Some("anna")).expect("get"),
        Value::Text("scuro".into())
    );
    assert_eq!(
        s.get("ui.theme", Some("marco")).expect("get"),
        Value::Text("chiaro".into())
    );
}

#[test]
fn rejects_wrong_scope_and_values() {
    let mut s = store();
    assert!(s.get("ui.theme", None).is_err());
    assert!(s.get("net.port", Some("anna")).is_err());
    assert!(
        s.set(
            "ui.theme",
            Some("a"),
            Value::Text("rosa".into()),
            "a",
            &[],
            1
        )
        .is_err()
    );
    assert!(
        s.set("ui.theme", Some("a"), Value::Int(1), "a", &[], 1)
            .is_err()
    );
    assert!(s.get("nope", None).is_err());
}

#[test]
fn capability_is_required() {
    let mut s = store();
    assert!(
        s.set("net.port", None, Value::Int(9000), "a", &[], 1)
            .is_err()
    );
    let caps = vec!["net.manage".to_owned()];
    assert!(
        s.set("net.port", None, Value::Int(9000), "root", &caps, 1)
            .is_ok()
    );
    assert!(
        s.set("net.port", None, Value::Int(80), "root", &caps, 2)
            .is_err()
    );
}

#[test]
fn undo_restores_previous_value() {
    let mut s = store();
    let caps = vec!["net.manage".to_owned()];
    s.set("net.port", None, Value::Int(9000), "root", &caps, 1)
        .expect("set");
    s.undo("root", &caps, 2).expect("undo");
    assert_eq!(s.get("net.port", None).expect("get"), Value::Int(8080));
    assert!(Settings::new().undo("a", &[], 1).is_err());
}

#[test]
fn reset_and_history() {
    let mut s = store();
    s.set(
        "ui.theme",
        Some("a"),
        Value::Text("scuro".into()),
        "a",
        &[],
        1,
    )
    .expect("set");
    s.reset("ui.theme", Some("a"), "a", &[], 2).expect("reset");
    assert_eq!(s.history().len(), 2);
    assert_eq!(
        s.get("ui.theme", Some("a")).expect("get"),
        Value::Text("chiaro".into())
    );
}

#[test]
fn registration_is_validated() {
    let mut s = store();
    assert!(
        s.register(def("Bad Id", Kind::Bool, Value::Bool(true), Scope::User))
            .is_err()
    );
    assert!(
        s.register(def("a..b", Kind::Bool, Value::Bool(true), Scope::User))
            .is_err()
    );
    assert!(
        s.register(def("ui.theme", Kind::Bool, Value::Bool(true), Scope::User))
            .is_err()
    );
    assert!(
        s.register(def(
            "x.y",
            Kind::Int { min: 5, max: 1 },
            Value::Int(3),
            Scope::User
        ))
        .is_err()
    );
    assert!(
        s.register(def(
            "x.z",
            Kind::Choice { options: vec![] },
            Value::Text("a".into()),
            Scope::User
        ))
        .is_err()
    );
    assert!(
        s.register(def(
            "t.x",
            Kind::Text { max_chars: 4 },
            Value::Text("toolong".into()),
            Scope::User
        ))
        .is_err()
    );
}

#[test]
fn text_rejects_control_characters() {
    let mut s = Settings::new();
    s.register(def(
        "n.name",
        Kind::Text { max_chars: 10 },
        Value::Text("ok".into()),
        Scope::Machine,
    ))
    .expect("reg");
    assert!(
        s.set("n.name", None, Value::Text("a\nb".into()), "a", &[], 1)
            .is_err()
    );
    assert_eq!(s.search("name").len(), 1);
}
