use std::path::{Path, PathBuf};

use solar_guard::{Capability, Interpreter, Manager, Shell};

use crate::*;

fn python() -> Option<PathBuf> {
    ["/usr/bin/python3", "/usr/local/bin/python3"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
}

fn fake_py() -> PathBuf {
    std::env::temp_dir().join("python")
}

fn project(dir: &tempfile::TempDir) -> PathBuf {
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("files")).expect("files");
    root
}

fn tc(py: &Path) -> Toolchains {
    let mut t = Toolchains::default();
    t.set_interpreter(Interpreter::Python, py).expect("py");
    t
}

#[test]
fn script_plan_is_confined_and_clean() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = project(&dir);
    let t = tc(&fake_py());
    let cap = Capability::run_script(Interpreter::Python, "a.py").expect("cap");
    let spec = plan_script(&t, &root, &cap, &["x".to_owned()], Limits::default()).expect("plan");
    assert_eq!(spec.cwd, root.join("files"));
    assert!(spec.args.starts_with(&["-I".to_owned(), "-B".to_owned()]));
    assert!(
        spec.env.iter().all(|(k, v)| !k.eq_ignore_ascii_case("path")
            || v.to_ascii_lowercase().ends_with("system32"))
    );
    assert!(
        plan_script(
            &t,
            &root,
            &cap,
            &vec!["a".to_owned(); MAX_ARGS + 1],
            Limits::default()
        )
        .is_err()
    );
    assert!(plan_script(&t, &root, &cap, &["a\0".to_owned()], Limits::default()).is_err());
    let missing = plan_script(&Toolchains::default(), &root, &cap, &[], Limits::default());
    assert_eq!(
        missing.expect_err("none").key(),
        "solar.error.exec.no_interpreter"
    );
}

#[test]
fn relative_toolchain_paths_are_rejected() {
    let mut t = Toolchains::default();
    assert!(
        t.set_interpreter(Interpreter::Python, Path::new("python"))
            .is_err()
    );
    assert!(t.set_shell(Shell::Cmd, Path::new("cmd.exe")).is_err());
}

#[test]
fn install_plan_only_pip_with_pinned_version() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = project(&dir);
    let t = tc(&fake_py());
    let ok = Capability::install_package(Manager::Pip, "requests", "2.32.0").expect("cap");
    let spec = plan_install(&t, &root, &ok, Limits::default()).expect("plan");
    assert!(spec.args.contains(&"requests==2.32.0".to_owned()));
    assert!(spec.args.contains(&"--only-binary=:all:".to_owned()));
    let npm = Capability::install_package(Manager::Npm, "left-pad", "1.0.0").expect("cap");
    assert!(plan_install(&t, &root, &npm, Limits::default()).is_err());
    let loose = Capability::install_package(Manager::Pip, "requests", "1.0+evil").expect("cap");
    assert!(plan_install(&t, &root, &loose, Limits::default()).is_err());
}

#[test]
fn shell_plan_wsl_unsupported_and_capability_mismatch() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = project(&dir);
    let mut t = Toolchains::default();
    t.set_shell(Shell::Wsl, &fake_py()).expect("sh");
    let wsl = Capability::run_shell(Shell::Wsl, "ls").expect("cap");
    assert!(plan_shell(&t, &root, &wsl, Limits::default()).is_err());
    let script = Capability::run_script(Interpreter::Python, "a.py").expect("cap");
    assert!(plan_shell(&t, &root, &script, Limits::default()).is_err());
}

#[test]
fn process_backend_runs_with_clean_environment() {
    let Some(py) = python() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let root = project(&dir);
    std::fs::write(
        root.join("files/a.py"),
        "import os,sys\nprint(sorted(os.environ)[:3])\nprint('HOME' in os.environ, 'SECRET_X' in os.environ)\nsys.exit(3)\n",
    )
    .expect("w");
    let cap = Capability::run_script(Interpreter::Python, "a.py").expect("cap");
    let spec = plan_script(&tc(&py), &root, &cap, &[], Limits::default()).expect("plan");
    let out = ProcessBackend.run(&spec).expect("run");
    assert_eq!(out.exit_code, Some(3));
    let text = String::from_utf8(out.stdout).expect("utf8");
    assert!(text.contains("True False"), "{text}");
}

#[test]
fn timeout_and_output_caps() {
    let Some(py) = python() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let root = project(&dir);
    std::fs::write(root.join("files/slow.py"), "import time\ntime.sleep(30)\n").expect("w");
    std::fs::write(root.join("files/loud.py"), "print('x' * 100000)\n").expect("w");
    let limits = Limits {
        timeout_ms: 300,
        ..Limits::default()
    };
    let slow = Capability::run_script(Interpreter::Python, "slow.py").expect("cap");
    let spec = plan_script(&tc(&py), &root, &slow, &[], limits).expect("plan");
    let out = ProcessBackend.run(&spec).expect("run");
    assert!(out.timed_out);
    assert!(out.duration_ms < 5000);
    let limits = Limits {
        max_output: 1000,
        ..Limits::default()
    };
    let loud = Capability::run_script(Interpreter::Python, "loud.py").expect("cap");
    let spec = plan_script(&tc(&py), &root, &loud, &[], limits).expect("plan");
    let out = ProcessBackend.run(&spec).expect("run");
    assert!(out.truncated);
    assert_eq!(out.stdout.len(), 1000);
}

#[test]
fn spawn_failure_is_reported_not_swallowed() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = project(&dir);
    let t = tc(&std::env::temp_dir().join("nonexistent-dir").join("python"));
    let cap = Capability::run_script(Interpreter::Python, "a.py").expect("cap");
    let spec = plan_script(&t, &root, &cap, &[], Limits::default()).expect("plan");
    assert_eq!(
        ProcessBackend.run(&spec).expect_err("spawn").key(),
        "solar.error.exec.spawn"
    );
}

#[test]
fn fake_backend_records_specs() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = project(&dir);
    let fake = FakeBackend::new(Level::Contained, Outcome::default());
    let cap = Capability::run_script(Interpreter::Python, "a.py").expect("cap");
    let spec = plan_script(&tc(&fake_py()), &root, &cap, &[], Limits::default()).expect("plan");
    fake.run(&spec).expect("run");
    assert_eq!(fake.seen.lock().expect("lock").len(), 1);
    assert!(Level::Contained > Level::Direct);
}
