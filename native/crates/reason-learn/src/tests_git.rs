use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::{GitStore, LearnError, Outcome, Store, apply_committed, parse, undo_committed};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("reason-learn-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn manifest(path: &str, content: &str) -> crate::Manifest {
    parse(
        &serde_json::json!({"proposals":[{"path":path,"content":content,"provenance":"human","sources":[]}]})
            .to_string(),
    )
    .expect("manifest")
}

fn log_count(dir: &PathBuf) -> usize {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["log", "--oneline"])
        .output()
        .expect("git");
    String::from_utf8_lossy(&out.stdout).lines().count()
}

#[test]
fn plain_folder_is_dry_run_only() {
    let dir = temp("plain");
    fs::create_dir_all(&dir).expect("dir");
    let mut store = GitStore::open(&dir).expect("open");
    assert!(!store.versioned());
    let out = apply_committed(&mut store, &manifest("memory/a.md", "uno")).expect("apply");
    assert!(matches!(out, Outcome::DryRun(_)));
    assert!(!dir.join("memory").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn apply_commits_and_undo_commits_back() {
    let dir = temp("flow");
    let mut store = GitStore::init(&dir).expect("init");
    assert!(store.versioned());
    let base = log_count(&dir);
    let Outcome::Applied(receipt) =
        apply_committed(&mut store, &manifest("memory/a.md", "uno")).expect("apply")
    else {
        panic!("not applied");
    };
    assert_eq!(
        fs::read_to_string(dir.join("memory/a.md")).expect("read"),
        "uno"
    );
    assert_eq!(log_count(&dir), base + 1);
    undo_committed(&mut store, &receipt).expect("undo");
    assert!(!dir.join("memory/a.md").exists());
    assert_eq!(log_count(&dir), base + 2);
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn symlinks_are_refused() {
    let dir = temp("link");
    let mut store = GitStore::init(&dir).expect("init");
    let outside = temp("outside");
    fs::create_dir_all(&outside).expect("outside");
    std::os::unix::fs::symlink(&outside, dir.join("memory")).expect("link");
    let result = apply_committed(&mut store, &manifest("memory/a.md", "uno"));
    assert!(matches!(result, Err(LearnError::Store)));
    assert!(!outside.join("a.md").exists());
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&outside);
}

#[test]
fn invalid_paths_never_touch_disk() {
    let dir = temp("paths");
    let store = GitStore::init(&dir).expect("init");
    assert!(store.read("../x.md").is_err());
    assert!(store.read("memory/../../x.md").is_err());
    assert!(store.read("/etc/passwd").is_err());
    assert_eq!(store.read("memory/none.md"), Ok(None));
    let _ = fs::remove_dir_all(&dir);
}
