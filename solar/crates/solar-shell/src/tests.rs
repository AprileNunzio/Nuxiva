use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_vault::{KeySource, StaticKeySource};

use crate::*;

const TR_OPEN: &str = "@tr(\"\" => \"";

fn ui_files() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui");
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).expect("ui dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found
}

fn ui_keys() -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for path in ui_files() {
        let text = std::fs::read_to_string(path).expect("read");
        let mut rest = text.as_str();
        while let Some(at) = rest.find(TR_OPEN) {
            let tail = &rest[at + TR_OPEN.len()..];
            let end = tail.find('"').expect("close");
            keys.insert(tail[..end].to_owned());
            rest = &tail[end..];
        }
    }
    keys
}

fn catalog(locale: &str) -> BTreeSet<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("lang")
        .join(locale)
        .join("LC_MESSAGES/nuxiva-solar-shell.po");
    let text = std::fs::read_to_string(path).expect("po");
    let mut keys = BTreeSet::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(id) = line
            .strip_prefix("msgid \"")
            .and_then(|l| l.strip_suffix('"'))
        {
            let translated = lines
                .peek()
                .and_then(|n| n.strip_prefix("msgstr \""))
                .is_some_and(|n| n.len() > 1);
            if !id.is_empty() && translated {
                keys.insert(id.to_owned());
            }
        }
    }
    keys
}

#[test]
fn every_ui_key_is_translated_in_every_locale() {
    let used = ui_keys();
    assert!(used.len() >= 8);
    for locale in LOCALES {
        assert_eq!(catalog(locale), used, "{locale}");
    }
}

#[test]
fn ui_has_no_hardcoded_visible_text() {
    for path in ui_files() {
        let text = std::fs::read_to_string(path).expect("read");
        for line in text.lines().filter(|l| l.trim_start().starts_with("text:")) {
            assert!(
                !line.contains(": \"") || line.contains("@tr(") || line.contains("\"\""),
                "{line}"
            );
        }
    }
}

#[test]
fn layout_breakpoints() {
    for (width, expected) in [
        (320, Layout::Compact),
        (360, Layout::Compact),
        (719, Layout::Compact),
        (720, Layout::Wide),
        (1280, Layout::Wide),
        (1920, Layout::Wide),
    ] {
        assert_eq!(layout_for(width), expected, "{width}");
    }
}

#[test]
fn locale_selection() {
    assert_eq!(pick_locale("it-IT"), "it");
    assert_eq!(pick_locale("fr_FR.UTF-8"), "fr");
    assert_eq!(pick_locale("ES"), "es");
    assert_eq!(pick_locale("de-DE"), "en");
    assert_eq!(pick_locale(""), "en");
}

#[derive(Debug)]
struct Reverse;

impl KeyProtector for Reverse {
    fn protect(&self, plain: &[u8]) -> solar_domain::SolarResult<Vec<u8>> {
        Ok(plain.iter().rev().copied().collect())
    }

    fn unprotect(&self, sealed: &[u8]) -> solar_domain::SolarResult<Vec<u8>> {
        Ok(sealed.iter().rev().copied().collect())
    }
}

#[test]
fn key_store_creates_then_reuses_and_detects_corruption() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("keys").join("vault.key");
    let make = || {
        KeyStore::new(
            path.clone(),
            Arc::new(Reverse),
            Arc::new(CounterEntropy::default()),
        )
    };
    assert!(make().key().is_ok());
    let first = std::fs::read(&path).expect("stored");
    assert_eq!(first.len(), 32);
    assert!(make().key().is_ok());
    assert_eq!(std::fs::read(&path).expect("stored"), first);
    std::fs::write(&path, b"short").expect("corrupt");
    assert!(make().key().is_err());
}

#[test]
fn controller_end_to_end_with_restart() {
    let dir = tempfile::tempdir().expect("tmp");
    let open = || {
        open_controller(
            dir.path(),
            &StaticKeySource::new([9; 32]),
            Arc::new(FixedClock::new(5_000)),
            Arc::new(CounterEntropy::default()),
        )
        .expect("controller")
    };
    let mut first = open();
    assert!(first.projects().expect("list").is_empty());
    let project = first.create_project("Mia Casa").expect("create");
    assert_eq!(project.name, "Mia Casa");
    assert!(first.history(&project.id).expect("history").is_empty());
    let sent = first.send(&project.id, "ciao").expect("send");
    assert!(sent.mine);
    assert!(first.create_project("../evil").is_err());
    assert!(first.send("zz", "x").is_err());
    drop(first);
    let mut second = open();
    assert_eq!(second.projects().expect("list").len(), 1);
    let history = second.history(&project.id).expect("history");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].text, "ciao");
}

#[test]
fn unreadable_conversation_does_not_block_the_project() {
    use solar_domain::Entropy;
    let dir = tempfile::tempdir().expect("tmp");
    let mut first = open_controller(
        dir.path(),
        &StaticKeySource::new([9; 32]),
        Arc::new(FixedClock::new(5_000)),
        Arc::new(CounterEntropy::default()),
    )
    .expect("controller");
    let project = first.create_project("Mia Casa").expect("create");
    first.send(&project.id, "ciao").expect("send");
    drop(first);
    let offset = CounterEntropy::default();
    for _ in 0..50 {
        offset.fill(&mut [0u8; 16]).expect("fill");
    }
    let mut second = open_controller(
        dir.path(),
        &StaticKeySource::new([7; 32]),
        Arc::new(FixedClock::new(6_000)),
        Arc::new(offset),
    )
    .expect("controller");
    assert!(second.history(&project.id).expect("history").is_empty());
    assert_eq!(second.damaged(), 1);
    second.send(&project.id, "di nuovo").expect("send");
    assert_eq!(second.history(&project.id).expect("history").len(), 1);
}

#[test]
fn theme_colors_map_without_loss() {
    let color = to_color(solar_design::Rgb(12, 34, 56));
    assert_eq!((color.red(), color.green(), color.blue()), (12, 34, 56));
}
