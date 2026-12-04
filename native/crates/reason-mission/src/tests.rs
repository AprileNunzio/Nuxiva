use super::*;

fn contract() -> Contract {
    Contract::parse(
        r#"{"max_steps":3,"wall_ms":60000,"effects":["read","write"],"scope":["/data/docs"],"criteria":[{"capability":"files.write","proof":"verified"}]}"#,
    )
    .expect("valid")
}

fn step(cap: &str, effect: &str, paths: &[&str]) -> Planned {
    Planned {
        capability: cap.into(),
        effects: vec![effect.into()],
        paths: paths.iter().map(|p| (*p).to_owned()).collect(),
    }
}

#[test]
fn parse_rejects_unknown_fields_and_bad_limits() {
    assert!(Contract::parse(r#"{"max_steps":3,"wall_ms":1,"effects":[],"x":1}"#).is_err());
    assert!(Contract::parse(r#"{"max_steps":0,"wall_ms":1,"effects":[]}"#).is_err());
    assert!(Contract::parse(r#"{"max_steps":65,"wall_ms":1,"effects":[]}"#).is_err());
    assert!(Contract::parse(r#"{"max_steps":1,"wall_ms":0,"effects":[]}"#).is_err());
    assert!(Contract::parse(r#"{"max_steps":1,"wall_ms":1,"effects":["BAD"]}"#).is_err());
    assert!(
        Contract::parse(r#"{"max_steps":1,"wall_ms":1,"effects":[],"scope":["../x"]}"#).is_err()
    );
    let big = format!(
        r#"{{"max_steps":1,"wall_ms":1,"effects":["{}"]}}"#,
        "a".repeat(MAX_CONTRACT_BYTES)
    );
    assert!(matches!(Contract::parse(&big), Err(MissionError::TooLarge)));
}

#[test]
fn duplicate_criteria_are_refused() {
    let text = r#"{"max_steps":2,"wall_ms":1,"effects":[],"criteria":[{"capability":"a","proof":"verified"},{"capability":"a","proof":"unverified"}]}"#;
    assert!(Contract::parse(text).is_err());
}

#[test]
fn admit_accepts_a_plan_inside_the_contract() {
    let plan = [
        step("files.read", "read", &["/data/docs/a.txt"]),
        step("files.write", "write", &["/data/docs/b.txt"]),
    ];
    assert_eq!(contract().admit(&plan), None);
}

#[test]
fn admit_refuses_each_kind_of_breach() {
    let c = contract();
    let many = vec![step("files.write", "write", &[]); 4];
    assert_eq!(c.admit(&many), Some(Breach::TooManySteps));
    assert_eq!(
        c.admit(&[step("files.write", "delete", &[])]),
        Some(Breach::Effect(0))
    );
    let outside = [
        step("files.read", "read", &[]),
        step("files.write", "write", &["/etc/passwd"]),
    ];
    assert_eq!(c.admit(&outside), Some(Breach::Path(1)));
    let traversal = [step("files.write", "write", &["/data/docs/../secret"])];
    assert_eq!(c.admit(&traversal), Some(Breach::Path(0)));
    let sibling = [step("files.write", "write", &["/data/docs2/x"])];
    assert_eq!(c.admit(&sibling), Some(Breach::Path(0)));
    assert_eq!(
        c.admit(&[step("files.read", "read", &[])]),
        Some(Breach::Unreachable(0))
    );
}

#[test]
fn judge_requires_the_declared_proof() {
    let c = contract();
    assert_eq!(c.judge(&[]), Verdict::Unmet(vec![0]));
    let weak = [Done {
        capability: "files.write".into(),
        proof: Some(Proof::Unverified),
    }];
    assert_eq!(c.judge(&weak), Verdict::Unmet(vec![0]));
    let none = [Done {
        capability: "files.write".into(),
        proof: None,
    }];
    assert_eq!(c.judge(&none), Verdict::Unmet(vec![0]));
    let good = [Done {
        capability: "files.write".into(),
        proof: Some(Proof::Verified),
    }];
    assert_eq!(c.judge(&good), Verdict::Met);
}

#[test]
fn normalize_rules() {
    assert_eq!(normalize("/a//b/./c").as_deref(), Some("/a/b/c"));
    assert_eq!(normalize("a/b").as_deref(), Some("a/b"));
    assert_eq!(normalize("/a/../b"), None);
    assert_eq!(normalize(""), None);
    assert_eq!(normalize("a\\b"), None);
    assert_eq!(normalize("a\0b"), None);
    assert!(inside("/a/b", "/a"));
    assert!(inside("/a", "/a"));
    assert!(!inside("/ab", "/a"));
    assert!(inside("/x", "/"));
}
