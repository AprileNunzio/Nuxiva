use crate::{
    Config, Keyed, Kind, Lexicon, Proposal, SplitError, assess, enumerated, language, validate,
};

const KEY: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00112233445566778899aabbccddeeff0";

fn keyed() -> Keyed {
    Keyed::from_hex(KEY).expect("key")
}

fn proposal(raw: &str) -> Proposal {
    serde_json::from_str(raw).expect("proposal")
}

#[test]
fn splits_two_grounded_commands_with_parallel_question() {
    let text = "Accendi la luce in cucina e dimmi che tempo fa domani";
    let plan = validate(
        text,
        &proposal(r#"{"tasks":[{"text":"accendi la luce in cucina","kind":"act"},{"text":"dimmi che tempo fa domani","kind":"ask"}]}"#),
        &Config::default(),
    )
    .expect("plan");
    assert!(plan.multi);
    assert_eq!(plan.tasks.len(), 2);
    assert_eq!(plan.waves.len(), 1);
    assert_eq!(plan.waves[0].sequential, vec![0]);
    assert_eq!(plan.waves[0].parallel, vec![1]);
    assert_eq!(plan.gaps, vec!["e".to_owned()]);
}

#[test]
fn dependent_task_waits_for_its_source() {
    let text = "Cerca le previsioni di domani e mandale a Marco";
    let plan = validate(
        text,
        &proposal(r#"{"tasks":[{"span":"mandale a Marco","text":"manda le previsioni di domani a Marco","kind":"act","after":[1]},{"text":"cerca le previsioni di domani","kind":"ask"}]}"#),
        &Config::default(),
    )
    .expect("plan");
    assert_eq!(plan.tasks[0].text, "cerca le previsioni di domani");
    assert_eq!(plan.tasks[1].after, vec![0]);
    assert_eq!(plan.waves.len(), 2);
    assert_eq!(plan.waves[1].sequential, vec![1]);
}

#[test]
fn invented_tasks_are_rejected() {
    let text = "Accendi la luce e spegni la radio";
    let err = validate(
        text,
        &proposal(
            r#"{"tasks":[{"text":"accendi la luce"},{"text":"cancella tutti i file del server"}]}"#,
        ),
        &Config::default(),
    )
    .expect_err("ungrounded");
    assert_eq!(err, SplitError::Ungrounded);
}

#[test]
fn cycles_are_rejected() {
    let text = "prepara il caffè poi apri la porta";
    let err = validate(
        text,
        &proposal(r#"{"tasks":[{"text":"prepara il caffè","after":[1]},{"text":"apri la porta","after":[0]}]}"#),
        &Config::default(),
    )
    .expect_err("cycle");
    assert_eq!(err, SplitError::Cycle);
}

#[test]
fn partial_split_is_rejected_for_low_coverage() {
    let text = "Accendi la luce del salotto e poi metti la musica rilassante in camera da letto";
    let err = validate(
        text,
        &proposal(r#"{"tasks":[{"text":"accendi la luce"},{"text":"musica"}]}"#),
        &Config::default(),
    )
    .expect_err("coverage");
    assert_eq!(err, SplitError::LowCoverage);
}

#[test]
fn one_task_means_single_and_duplicates_collapse() {
    let text = "compra pane e latte";
    let plan = validate(
        text,
        &proposal(r#"{"tasks":[{"text":"compra pane e latte"},{"text":"compra pane e latte"}]}"#),
        &Config::default(),
    )
    .expect("plan");
    assert!(!plan.multi);
}

#[test]
fn works_without_spaces_in_any_script() {
    let text = "电灯打开。音乐播放。";
    let plan = validate(
        text,
        &proposal(
            r#"{"tasks":[{"text":"电灯打开","kind":"act"},{"text":"音乐播放","kind":"act"}]}"#,
        ),
        &Config::default(),
    )
    .expect("plan");
    assert!(plan.multi);
    assert_eq!(plan.waves[0].sequential, vec![0, 1]);
}

#[test]
fn list_structure_splits_without_a_model() {
    let text =
        "1. spegni le luci del garage\n2. chiudi il cancello principale\n3. avvia la lavatrice";
    let plan = enumerated(text, &Config::default()).expect("plan");
    assert!(plan.multi);
    assert_eq!(plan.tasks.len(), 3);
    assert_eq!(plan.tasks[1].text, "chiudi il cancello principale");
    assert!(plan.tasks.iter().all(|t| t.kind == Kind::Act));
}

#[test]
fn decimals_do_not_cut() {
    let text = "imposta il termostato a 21.5 gradi in salotto";
    let plan = enumerated(text, &Config::default()).expect("plan");
    assert!(!plan.multi);
    let lex = Lexicon::default();
    let seen = assess(
        text,
        "it",
        &lex,
        &keyed(),
        &Config {
            warmup: 0,
            ..Config::default()
        },
    )
    .expect("assess");
    assert_eq!(seen.score_bps, 0);
    assert!(!seen.probe);
}

#[test]
fn learned_connector_opens_the_gate_and_misses_close_it() {
    let config = Config {
        warmup: 0,
        ..Config::default()
    };
    let key = keyed();
    let mut lex = Lexicon::default();
    let text = "accendi la luce e spegni la tv";
    assert!(!assess(text, "it", &lex, &key, &config).expect("a").probe);
    for _ in 0..4 {
        lex.learn("it", text, Some(&["e".to_owned()]), &key, &config);
    }
    let opened = assess(
        "apri la finestra e chiudi la porta",
        "it",
        &lex,
        &key,
        &config,
    )
    .expect("a");
    assert!(opened.probe);
    for _ in 0..8 {
        lex.learn("it", "compra pane e latte fresco", None, &key, &config);
    }
    let closed = assess(
        "apri la finestra e chiudi la porta",
        "it",
        &lex,
        &key,
        &config,
    )
    .expect("a");
    assert!(!closed.probe);
    let raw = lex.to_json().expect("json");
    assert!(!raw.contains("\"e\""));
    assert_eq!(Lexicon::from_json(&raw).expect("back"), lex);
}

#[test]
fn warmup_probes_longer_utterances_only() {
    let config = Config::default();
    let lex = Lexicon::default();
    assert!(
        !assess("che ore sono", "it", &lex, &keyed(), &config)
            .expect("a")
            .probe
    );
    assert!(
        assess(
            "accendi la luce e spegni la tv",
            "it",
            &lex,
            &keyed(),
            &config
        )
        .expect("a")
        .probe
    );
}

#[test]
fn terminal_punctuation_raises_the_score() {
    let config = Config {
        warmup: 0,
        ..Config::default()
    };
    let seen = assess(
        "Che ore sono? E che tempo fa?",
        "it",
        &Lexicon::default(),
        &keyed(),
        &config,
    )
    .expect("a");
    assert!(seen.probe);
    assert!(seen.score_bps >= 6_000);
}

#[test]
fn rejects_bad_inputs() {
    assert_eq!(
        Keyed::from_hex("00").expect_err("k"),
        SplitError::InvalidKey
    );
    assert_eq!(
        Keyed::from_hex(&"0".repeat(64)).expect_err("k"),
        SplitError::InvalidKey
    );
    assert_eq!(language("it-IT").expect("l"), "it");
    assert_eq!(language("").expect("l"), "und");
    assert_eq!(
        language("../etc").expect_err("l"),
        SplitError::InvalidLanguage
    );
    assert_eq!(
        Lexicon::from_json("{\"langs\":{\"x y\":{\"samples\":1,\"entries\":{}}}}").expect_err("s"),
        SplitError::InvalidState
    );
    assert!(Config::from_json("{\"max_tasks\":99}").is_err());
    assert!(Config::from_json("{\"unknown\":1}").is_err());
    let big = "a ".repeat(3000);
    assert_eq!(
        enumerated(&big, &Config::default()).expect_err("big"),
        SplitError::InputTooLarge
    );
}

#[test]
fn lexicon_stays_bounded() {
    let config = Config {
        lexicon_cap: 8,
        ..Config::default()
    };
    let key = keyed();
    let mut lex = Lexicon::default();
    for i in 0..40 {
        lex.learn("it", "x", Some(&[format!("w{i}")]), &key, &config);
    }
    assert_eq!(lex.langs["it"].entries.len(), 8);
}
