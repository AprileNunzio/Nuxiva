use crate::*;

fn drawing() -> Drawing {
    Drawing::parse(
        r#"{"name":"stanza","layers":[{"name":"MURI","color":7},{"name":"QUOTE","color":3}],
        "entities":[
        {"kind":"rect","layer":"MURI","min":[0,0],"max":[4000,3000]},
        {"kind":"line","layer":"MURI","from":[0,0],"to":[4000,3000]},
        {"kind":"circle","layer":"QUOTE","center":[2000,1500],"radius":250},
        {"kind":"text","layer":"QUOTE","at":[100,100],"height":120,"value":"Stanza 4.0 x 3.0 m"}]}"#,
    )
    .expect("parse")
}

#[test]
fn script_defines_layers_entities_and_saves() {
    let plan = CadPlan::new(&drawing(), Budget::default()).expect("plan");
    assert!(plan.script.contains("_-LAYER\n_M\nMURI\n_C\n7\nMURI"));
    assert!(
        plan.script
            .contains("_RECTANG\n0.0000,0.0000\n4000.0000,3000.0000")
    );
    assert!(
        plan.script
            .contains("_-TEXT\n100.0000,100.0000\n120.0000\n0\nStanza 4.0 x 3.0 m")
    );
    assert!(plan.script.trim_end().ends_with("_QUIT\n_Y"));
    assert_eq!(plan.expected, vec!["stanza.dwg"]);
}

#[test]
fn argv_uses_core_console_without_shell() {
    let v = argv("accoreconsole.exe", "seed.dwg", "nuxiva.scr");
    assert_eq!(
        v,
        [
            "accoreconsole.exe",
            "/i",
            "seed.dwg",
            "/s",
            "nuxiva.scr",
            "/l",
            "en-US"
        ]
    );
}

#[test]
fn rejects_injection_and_bad_geometry() {
    for bad in [
        r#"{"name":"a b","layers":[{"name":"L","color":1}],"entities":[]}"#,
        r#"{"name":"x","layers":[{"name":"L\n_SHELL","color":1}],"entities":[]}"#,
        r#"{"name":"x","layers":[{"name":"L","color":1}],"entities":[{"kind":"text","layer":"L","at":[0,0],"height":1,"value":"a\n_SHELL"}]}"#,
        r#"{"name":"x","layers":[{"name":"L","color":1}],"entities":[{"kind":"text","layer":"L","at":[0,0],"height":1,"value":"a\\b"}]}"#,
        r#"{"name":"x","layers":[{"name":"L","color":1}],"entities":[{"kind":"line","layer":"Z","from":[0,0],"to":[1,1]}]}"#,
        r#"{"name":"x","layers":[{"name":"L","color":1}],"entities":[{"kind":"circle","layer":"L","center":[0,0],"radius":-1}]}"#,
        r#"{"name":"x","layers":[{"name":"L","color":1}],"entities":[{"kind":"rect","layer":"L","min":[5,5],"max":[1,1]}]}"#,
        r#"{"name":"x","layers":[{"name":"L","color":1},{"name":"L","color":2}],"entities":[]}"#,
        r#"{"name":"x","layers":[{"name":"L","color":1}],"entities":[],"extra":1}"#,
    ] {
        let result =
            Drawing::parse(bad).and_then(|d| CadPlan::new(&d, Budget::default()).map(|_| ()));
        assert!(result.is_err(), "{bad}");
    }
}

#[test]
fn rejects_non_finite_and_huge_coordinates() {
    let mut d = drawing();
    d.entities.push(Entity::Line {
        layer: "MURI".into(),
        from: [0.0, 0.0],
        to: [f64::NAN, 1.0],
    });
    assert!(d.validate().is_err());
    let mut d = drawing();
    d.entities.push(Entity::Line {
        layer: "MURI".into(),
        from: [0.0, 0.0],
        to: [2.0e6, 1.0],
    });
    assert!(d.validate().is_err());
}

#[test]
fn entity_budget_is_enforced() {
    let mut d = drawing();
    let line = Entity::Line {
        layer: "MURI".into(),
        from: [0.0, 0.0],
        to: [1.0, 1.0],
    };
    d.entities = vec![line; MAX_ENTITIES + 1];
    assert_eq!(d.validate(), Err(CadError::Budget));
}

#[test]
fn missing_outputs_are_reported() {
    let plan = CadPlan::new(&drawing(), Budget::default()).expect("plan");
    assert_eq!(plan.missing(&[]), vec!["stanza.dwg"]);
    assert!(plan.missing(&["stanza.dwg".to_owned()]).is_empty());
}

#[test]
fn execute_fails_cleanly_when_console_is_absent() {
    let dir = std::env::temp_dir().join(format!("nuxiva-cad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let seed = dir.join("seed_src.dwg");
    std::fs::write(&seed, b"seed").expect("seed");
    let result = execute(
        "no-such-accoreconsole",
        &seed,
        &dir.join("work"),
        &drawing(),
        Budget::default(),
    );
    assert_eq!(result, Err(CadError::Invalid("run")));
}
