use std::path::{Path, PathBuf};

use solar_exec::{ExecBackend, Level, Limits, Spec};

use crate::AppContainerBackend;

fn cmd() -> PathBuf {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
    PathBuf::from(root).join("System32").join("cmd.exe")
}

struct Rig {
    _dir: tempfile::TempDir,
    root: PathBuf,
    secret: PathBuf,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().expect("tmp");
    let canonical = dir.path().canonicalize().expect("canon");
    let base = PathBuf::from(
        canonical
            .to_string_lossy()
            .trim_start_matches("\\\\?\\")
            .to_owned(),
    );
    let root = base.join("project");
    std::fs::create_dir_all(root.join("files")).expect("files");
    std::fs::create_dir_all(root.join(".solar").join("tmp")).expect("solar");
    let secret = base.join("secret.txt");
    std::fs::write(&secret, "TOP-SECRET-MARKER").expect("secret");
    Rig {
        _dir: dir,
        root,
        secret,
    }
}

fn spec(rig: &Rig, line: &str, limits: Limits) -> Spec {
    let tmp = rig.root.join(".solar").join("tmp");
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
    Spec {
        program: cmd(),
        args: vec![
            "/d".to_owned(),
            "/s".to_owned(),
            "/c".to_owned(),
            line.to_owned(),
        ],
        cwd: rig.root.join("files"),
        env: vec![
            ("TEMP".to_owned(), tmp.to_string_lossy().into_owned()),
            ("TMP".to_owned(), tmp.to_string_lossy().into_owned()),
            (
                "LOCALAPPDATA".to_owned(),
                rig.root
                    .join(".solar")
                    .join("localappdata")
                    .to_string_lossy()
                    .into_owned(),
            ),
            ("SystemRoot".to_owned(), root.clone()),
            ("windir".to_owned(), root.clone()),
            ("PATH".to_owned(), format!("{root}\\System32")),
            ("PATHEXT".to_owned(), ".COM;.EXE;.BAT;.CMD".to_owned()),
            ("ComSpec".to_owned(), cmd().to_string_lossy().into_owned()),
        ],
        limits,
        writable: vec![rig.root.join("files"), rig.root.join(".solar")],
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn reports_contained_level() {
    let backend = AppContainerBackend::new().expect("backend");
    assert_eq!(backend.level(), Level::Contained);
}

#[test]
fn project_directory_is_writable_inside_the_container() {
    let backend = AppContainerBackend::new().expect("backend");
    let rig = rig();
    let out = backend
        .run(&spec(
            &rig,
            "echo hi> out.txt & type out.txt",
            Limits::default(),
        ))
        .expect("run");
    assert_eq!(
        out.exit_code,
        Some(0),
        "{} {}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert!(text(&out.stdout).contains("hi"));
    assert!(rig.root.join("files").join("out.txt").exists());
}

#[test]
fn files_outside_the_project_are_not_readable() {
    let backend = AppContainerBackend::new().expect("backend");
    let rig = rig();
    let line = format!("type {}", rig.secret.display());
    let out = backend
        .run(&spec(&rig, &line, Limits::default()))
        .expect("run");
    assert_ne!(out.exit_code, Some(0));
    assert!(!text(&out.stdout).contains("TOP-SECRET-MARKER"));
}

#[test]
fn writes_outside_the_project_are_denied() {
    let backend = AppContainerBackend::new().expect("backend");
    let rig = rig();
    let target: &Path = rig.secret.parent().expect("parent");
    let line = format!("echo x> {}\\planted.txt", target.display());
    let out = backend
        .run(&spec(&rig, &line, Limits::default()))
        .expect("run");
    assert_ne!(out.exit_code, Some(0));
    assert!(!target.join("planted.txt").exists());
}

#[test]
fn runaway_process_is_killed_at_timeout() {
    let backend = AppContainerBackend::new().expect("backend");
    let rig = rig();
    let limits = Limits {
        timeout_ms: 1500,
        ..Limits::default()
    };
    let out = backend
        .run(&spec(&rig, "for /l %i in (1,1,2000000000) do @rem", limits))
        .expect("run");
    assert!(out.timed_out);
    assert!(out.duration_ms < 20_000);
}

#[test]
fn host_environment_does_not_leak() {
    let backend = AppContainerBackend::new().expect("backend");
    let rig = rig();
    let out = backend
        .run(&spec(&rig, "set", Limits::default()))
        .expect("run");
    let shown = text(&out.stdout).to_ascii_uppercase();
    assert!(!shown.contains("GITHUB"));
    assert!(!shown.contains("USERNAME="));
    assert!(shown.contains("TEMP="));
}

#[test]
fn output_is_capped() {
    let backend = AppContainerBackend::new().expect("backend");
    let rig = rig();
    let limits = Limits {
        max_output: 200,
        ..Limits::default()
    };
    let out = backend
        .run(&spec(
            &rig,
            "for /l %i in (1,1,5000) do @echo xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            limits,
        ))
        .expect("run");
    assert!(out.truncated);
    assert_eq!(out.stdout.len(), 200);
}

#[test]
fn dpapi_round_trip_and_tamper() {
    let sealed = crate::protect(b"secret-key-material").expect("protect");
    assert_ne!(sealed, b"secret-key-material");
    assert_eq!(
        crate::unprotect(&sealed).expect("unprotect"),
        b"secret-key-material"
    );
    let mut broken = sealed;
    let last = broken.len() - 1;
    broken[last] ^= 1;
    assert!(crate::unprotect(&broken).is_err());
}

#[test]
fn user_locale_is_a_tag() {
    let tag = crate::user_locale().expect("locale");
    assert!(!tag.is_empty() && tag.len() < 85);
}
