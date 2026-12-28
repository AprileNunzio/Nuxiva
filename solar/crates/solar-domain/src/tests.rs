use crate::testing::CounterEntropy;
use crate::*;

#[test]
fn id_roundtrip_and_rejects_garbage() {
    let id = ProjectId::generate(&CounterEntropy::default()).expect("id");
    assert_eq!(ProjectId::parse(&id.to_string()).expect("parse"), id);
    assert!(ProjectId::parse("ZZ").is_err());
    assert!(ProjectId::parse(&"A".repeat(32)).is_err());
    assert!(ProjectId::parse(&"g".repeat(32)).is_err());
}

#[test]
fn label_rules() {
    assert!(Label::parse("  ").is_err());
    assert!(Label::parse("a/b").is_err());
    assert!(Label::parse("a\u{202E}b").is_err());
    assert!(Label::parse(&"x".repeat(65)).is_err());
    assert_eq!(
        Label::parse(" Sito Città! ").expect("label").slug(),
        "sito-citt"
    );
    assert_eq!(Label::parse("日本").expect("label").slug(), "project");
}

#[test]
fn message_text_rules() {
    assert!(MessageText::parse("").is_err());
    assert!(MessageText::parse("a\0b").is_err());
    assert!(MessageText::parse(&"x".repeat(MAX_TEXT_BYTES + 1)).is_err());
    assert!(MessageText::parse("ciao").is_ok());
}

#[test]
fn project_dir_is_validated() {
    let id = ProjectId::generate(&CounterEntropy::default()).expect("id");
    let mut project = Project::new(id, Label::parse("Demo").expect("label"), 1);
    assert!(project.validate().is_ok());
    project.dir = "../evil".to_owned();
    assert!(project.validate().is_err());
}

#[test]
fn deserialization_is_strict() {
    let json = r#"{"id":"zz","name":"x","dir":"x","created_ms":1,"mode":"sandbox"}"#;
    assert!(serde_json::from_str::<Project>(json).is_err());
}
