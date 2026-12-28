use crate::*;
use nuxiva_nvr_calibrate::ModelClass;

fn card(name: &str, license: &str, class: ModelClass, weights: &[u8]) -> ModelCard {
    let hex = sha256_hex(weights);
    ModelCard {
        name: name.to_owned(),
        version: "1".to_owned(),
        license: license.to_owned(),
        source: "https://example.org/m".to_owned(),
        sha256: hex,
        dataset: "interno".to_owned(),
        classes: vec!["person".to_owned()],
        input_width: 320,
        input_height: 320,
        class,
        quantized: true,
    }
}

#[test]
fn copyleft_licenses_are_rejected() {
    let mut r = Registry::new();
    assert_eq!(
        r.register(card("a", "AGPL-3.0", ModelClass::Light, b"x")),
        Err(ModelError::License)
    );
    assert_eq!(
        r.register(card("a", "GPL-3.0-only", ModelClass::Light, b"x")),
        Err(ModelError::License)
    );
    assert!(
        r.register(card("a", "Apache-2.0", ModelClass::Light, b"x"))
            .is_ok()
    );
}

#[test]
fn duplicates_and_bad_fields_rejected() {
    let mut r = Registry::new();
    assert!(
        r.register(card("a", "MIT", ModelClass::Light, b"x"))
            .is_ok()
    );
    assert_eq!(
        r.register(card("a", "MIT", ModelClass::Light, b"x")),
        Err(ModelError::Duplicate)
    );
    let mut bad = card("b", "MIT", ModelClass::Light, b"x");
    bad.sha256 = "zz".to_owned();
    assert_eq!(r.register(bad), Err(ModelError::Hash));
    let mut empty = card("c", "MIT", ModelClass::Light, b"x");
    empty.classes.clear();
    assert_eq!(r.register(empty), Err(ModelError::Field));
}

#[test]
fn weights_must_match_hash() {
    let c = card("a", "MIT", ModelClass::Light, b"weights");
    assert!(c.verify(b"weights").is_ok());
    assert_eq!(c.verify(b"tampered"), Err(ModelError::Integrity));
}

#[test]
fn best_for_respects_class_cap() {
    let mut r = Registry::new();
    let _ = r.register(card("light", "MIT", ModelClass::Light, b"1"));
    let _ = r.register(card("heavy", "MIT", ModelClass::Heavy, b"2"));
    assert_eq!(
        r.best_for(ModelClass::Standard).map(|c| c.name.as_str()),
        Some("light")
    );
    assert_eq!(
        r.best_for(ModelClass::Heavy).map(|c| c.name.as_str()),
        Some("heavy")
    );
}
