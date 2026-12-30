use crate::*;

fn sample() -> NvrSettings {
    NvrSettings::defaults("/var/lib/nvrd")
}

#[test]
fn defaults_are_valid_and_private() {
    let s = sample();
    assert!(s.validate().is_ok());
    assert!(!s.biometrics);
}

#[test]
fn seal_open_round_trip() {
    let key = [7u8; 32];
    let blob = seal(&sample(), &key, &[1u8; 24]).unwrap_or_default();
    assert_eq!(open(&blob, &key), Ok(sample()));
}

#[test]
fn wrong_key_or_tamper_fails() {
    let key = [7u8; 32];
    let mut blob = seal(&sample(), &key, &[1u8; 24]).unwrap_or_default();
    assert_eq!(open(&blob, &[8u8; 32]), Err(SettingsError::Crypto));
    if let Some(b) = blob.last_mut() {
        *b ^= 1;
    }
    assert_eq!(open(&blob, &key), Err(SettingsError::Crypto));
    assert_eq!(open(&[0u8; 5], &key), Err(SettingsError::Crypto));
}

#[test]
fn invalid_values_are_rejected() {
    let mut s = sample();
    s.roots.data = "../etc".to_owned();
    assert_eq!(s.validate(), Err(SettingsError::Invalid));
    let mut s = sample();
    s.language = "xx".to_owned();
    assert_eq!(s.validate(), Err(SettingsError::Invalid));
    let mut s = sample();
    s.retention.segment_s = 5;
    assert_eq!(s.validate(), Err(SettingsError::Invalid));
    let mut s = sample();
    s.locks.keys.insert("unknown".to_owned());
    assert_eq!(s.validate(), Err(SettingsError::Invalid));
}

#[test]
fn load_rejects_unknown_fields_and_versions() {
    assert_eq!(load(b"{\"v\":2}"), Err(SettingsError::Version));
    assert_eq!(load(b"{}"), Err(SettingsError::Invalid));
    let mut v = serde_json::to_value(sample()).unwrap_or_default();
    if let Some(o) = v.as_object_mut() {
        o.insert("extra".to_owned(), serde_json::Value::Bool(true));
    }
    assert_eq!(load(v.to_string().as_bytes()), Err(SettingsError::Invalid));
    assert_eq!(load(&vec![b' '; 70_000]), Err(SettingsError::TooLarge));
}

#[test]
fn does_not_depend_on_general_config() {
    let manifest = include_str!("../Cargo.toml");
    assert!(!manifest.contains("config-core"));
}

#[test]
fn telegram_requires_well_formed_token_and_chat_and_old_files_still_load() {
    let mut s = sample();
    assert!(s.validate().is_ok());
    s.telegram.enabled = true;
    assert!(s.validate().is_err());
    s.telegram.token = "123456789:AAH-abcdefghijklmnopqrstuvwxyz012345".to_owned();
    s.telegram.chat = "-1001234567890".to_owned();
    assert!(s.validate().is_ok());
    s.telegram.chat = "12;rm".to_owned();
    assert!(s.validate().is_err());
    s.telegram.chat = "42".to_owned();
    s.telegram.token = "bad".to_owned();
    assert!(s.validate().is_err());
    let mut legacy = serde_json::to_value(sample()).unwrap_or_default();
    legacy.as_object_mut().map(|o| o.remove("telegram"));
    let bytes = serde_json::to_vec(&legacy).unwrap_or_default();
    assert!(crate::migrate::load(&bytes).is_ok());
}

#[test]
fn broker_requires_valid_host_and_port_when_mqtt_is_on() {
    let mut s = sample();
    s.integration.mqtt = true;
    assert_eq!(s.validate(), Err(SettingsError::Invalid));
    s.broker.host = "broker.example.org".to_owned();
    s.broker.port = 8883;
    assert!(s.validate().is_ok());
    s.broker.host = "bad host/".to_owned();
    assert_eq!(s.validate(), Err(SettingsError::Invalid));
    s.broker.host = "broker.example.org".to_owned();
    s.broker.pass = "x".to_owned();
    assert_eq!(s.validate(), Err(SettingsError::Invalid));
    s.broker.user = "u".to_owned();
    let blob = seal(&s, &[7u8; 32], &[1u8; 24]).unwrap_or_default();
    assert_eq!(open(&blob, &[7u8; 32]), Ok(s));
}
