use std::fs;
use std::sync::Arc;

use solar_domain::ExecMode;
use solar_domain::testing::{CounterEntropy, FixedClock};

use crate::*;

fn store(dir: &tempfile::TempDir) -> ProjectStore {
    ProjectStore::open(
        dir.path(),
        Arc::new(FixedClock::new(1000)),
        Arc::new(CounterEntropy::default()),
    )
    .expect("store")
}

#[test]
fn create_list_get_and_isolation() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = store(&dir);
    let a = s.create("Sito Web").expect("a");
    let b = s.create("Sito Web").expect("b");
    assert_ne!(a.dir, b.dir);
    let listing = s.list().expect("list");
    assert_eq!(listing.projects.len(), 2);
    assert!(listing.damaged.is_empty());
    s.files(a.id).expect("f").write("a.txt", b"uno").expect("w");
    assert!(s.files(b.id).expect("f").read("a.txt").is_err());
    assert_eq!(s.get(a.id).expect("get"), a);
}

#[test]
fn mode_defaults_to_sandbox_and_persists() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = store(&dir);
    let p = s.create("X").expect("p");
    assert_eq!(p.mode, ExecMode::Sandbox);
    s.set_mode(p.id, ExecMode::Direct).expect("mode");
    assert_eq!(s.get(p.id).expect("get").mode, ExecMode::Direct);
}

#[test]
fn rejects_hostile_names_and_flags_damaged() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = store(&dir);
    assert!(s.create("../x").is_err());
    let p = s.create("ok").expect("p");
    fs::write(dir.path().join(&p.dir).join("project.json"), b"{").expect("w");
    let listing = s.list().expect("list");
    assert!(listing.projects.is_empty());
    assert_eq!(listing.damaged, vec![p.dir]);
}

#[test]
fn file_confinement() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = store(&dir);
    let p = s.create("c").expect("p");
    let f = s.files(p.id).expect("f");
    for bad in [
        "../x",
        "/etc/passwd",
        "a/../b",
        "C:/x",
        "a\\b",
        "con.txt",
        "a:stream",
        "x.",
        "a//b",
    ] {
        assert!(f.write(bad, b"x").is_err(), "{bad}");
    }
    assert!(f.write("", b"x").is_err());
    assert!(
        f.write(
            "big",
            &vec![0u8; usize::try_from(MAX_FILE_BYTES).expect("n") + 1]
        )
        .is_err()
    );
    f.write("src/main.rs", b"fn main() {}").expect("w");
    f.write("src/main.rs", b"fn main() { }").expect("overwrite");
    assert_eq!(f.read("src/main.rs").expect("r"), b"fn main() { }");
    let names: Vec<_> = f.list("").expect("l").into_iter().map(|e| e.name).collect();
    assert_eq!(names, vec!["src"]);
    f.remove("src/main.rs").expect("rm");
    assert!(f.read("src/main.rs").is_err());
    assert!(f.remove("").is_err());
}

#[cfg(unix)]
#[test]
fn symlinks_are_refused() {
    let dir = tempfile::tempdir().expect("tmp");
    let outside = tempfile::tempdir().expect("out");
    fs::write(outside.path().join("secret"), b"s").expect("w");
    let s = store(&dir);
    let p = s.create("l").expect("p");
    let files_dir = dir.path().join(&p.dir).join("files");
    std::os::unix::fs::symlink(outside.path(), files_dir.join("esc")).expect("ln");
    let f = s.files(p.id).expect("f");
    assert!(f.read("esc/secret").is_err());
    assert!(f.write("esc/new", b"x").is_err());
    assert!(f.list("").expect("l").is_empty());
}
