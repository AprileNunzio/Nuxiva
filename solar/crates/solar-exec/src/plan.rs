use std::path::Path;

use solar_domain::{SolarError, SolarResult};
use solar_guard::{Capability, Interpreter, Manager, Shell};

use crate::backend::{Limits, Spec};
use crate::toolchain::Toolchains;

pub const MAX_ARGS: usize = 32;
const MAX_ARG_BYTES: usize = 1024;

fn check_args(args: &[String]) -> SolarResult<()> {
    if args.len() > MAX_ARGS
        || args
            .iter()
            .any(|a| a.len() > MAX_ARG_BYTES || a.contains('\0'))
    {
        return Err(SolarError::limit("solar.error.exec.args"));
    }
    Ok(())
}

fn base_env(project_dir: &Path) -> Vec<(String, String)> {
    let tmp = project_dir.join(".solar").join("tmp");
    let tmp_text = tmp.to_string_lossy().into_owned();
    let mut env = vec![
        ("TEMP".to_owned(), tmp_text.clone()),
        ("TMP".to_owned(), tmp_text.clone()),
        ("HOME".to_owned(), tmp_text),
        (
            "LOCALAPPDATA".to_owned(),
            project_dir
                .join(".solar")
                .join("localappdata")
                .to_string_lossy()
                .into_owned(),
        ),
        ("PYTHONNOUSERSITE".to_owned(), "1".to_owned()),
        ("PYTHONDONTWRITEBYTECODE".to_owned(), "1".to_owned()),
        ("PYTHONIOENCODING".to_owned(), "utf-8".to_owned()),
        ("NO_COLOR".to_owned(), "1".to_owned()),
    ];
    if let Ok(root) = std::env::var("SystemRoot") {
        env.push(("PATH".to_owned(), format!("{root}\\System32")));
        env.push(("SystemRoot".to_owned(), root.clone()));
        env.push(("windir".to_owned(), root));
        env.push(("PATHEXT".to_owned(), ".COM;.EXE;.BAT;.CMD".to_owned()));
        if let Ok(comspec) = std::env::var("ComSpec") {
            env.push(("ComSpec".to_owned(), comspec));
        }
    }
    env
}

fn writable(project_dir: &Path) -> Vec<std::path::PathBuf> {
    vec![project_dir.join("files"), project_dir.join(".solar")]
}

pub fn plan_script(
    toolchains: &Toolchains,
    project_dir: &Path,
    capability: &Capability,
    args: &[String],
    limits: Limits,
) -> SolarResult<Spec> {
    check_args(args)?;
    let Capability::RunScript { interpreter, file } = capability else {
        return Err(SolarError::invalid("solar.error.exec.capability"));
    };
    let program = toolchains.interpreter(*interpreter)?.to_path_buf();
    let script = project_dir.join("files").join(file);
    let script_text = script.to_string_lossy().into_owned();
    let mut argv = match interpreter {
        Interpreter::Python => vec!["-I".to_owned(), "-B".to_owned(), script_text],
        Interpreter::PowerShell => vec![
            "-NoProfile".to_owned(),
            "-NonInteractive".to_owned(),
            "-ExecutionPolicy".to_owned(),
            "Bypass".to_owned(),
            "-File".to_owned(),
            script_text,
        ],
        Interpreter::Node => vec![script_text],
        Interpreter::Cmd => vec!["/d".to_owned(), "/c".to_owned(), script_text],
    };
    argv.extend(args.iter().cloned());
    Ok(Spec {
        program,
        args: argv,
        cwd: project_dir.join("files"),
        env: base_env(project_dir),
        limits,
        writable: writable(project_dir),
    })
}

pub fn plan_shell(
    toolchains: &Toolchains,
    project_dir: &Path,
    capability: &Capability,
    limits: Limits,
) -> SolarResult<Spec> {
    let Capability::RunShell { shell, line } = capability else {
        return Err(SolarError::invalid("solar.error.exec.capability"));
    };
    let program = toolchains.shell(*shell)?.to_path_buf();
    let args = match shell {
        Shell::PowerShell => vec![
            "-NoProfile".to_owned(),
            "-NonInteractive".to_owned(),
            "-Command".to_owned(),
            line.clone(),
        ],
        Shell::Cmd => vec![
            "/d".to_owned(),
            "/s".to_owned(),
            "/c".to_owned(),
            line.clone(),
        ],
        Shell::Wsl => return Err(SolarError::invalid("solar.error.exec.shell_unsupported")),
    };
    Ok(Spec {
        program,
        args,
        cwd: project_dir.join("files"),
        env: base_env(project_dir),
        limits,
        writable: writable(project_dir),
    })
}

pub fn plan_install(
    toolchains: &Toolchains,
    project_dir: &Path,
    capability: &Capability,
    limits: Limits,
) -> SolarResult<Spec> {
    let Capability::InstallPackage {
        manager,
        name,
        version,
    } = capability
    else {
        return Err(SolarError::invalid("solar.error.exec.capability"));
    };
    if *manager != Manager::Pip {
        return Err(SolarError::invalid("solar.error.exec.manager_unsupported"));
    }
    if version
        .chars()
        .any(|c| !(c.is_ascii_alphanumeric() || c == '.'))
        || version.is_empty()
    {
        return Err(SolarError::invalid("solar.error.exec.version"));
    }
    let program = toolchains.interpreter(Interpreter::Python)?.to_path_buf();
    let target = project_dir.join(".solar").join("site");
    Ok(Spec {
        program,
        args: vec![
            "-I".to_owned(),
            "-m".to_owned(),
            "pip".to_owned(),
            "install".to_owned(),
            "--no-input".to_owned(),
            "--disable-pip-version-check".to_owned(),
            "--only-binary=:all:".to_owned(),
            "--no-deps".to_owned(),
            "--target".to_owned(),
            target.to_string_lossy().into_owned(),
            format!("{name}=={version}"),
        ],
        cwd: project_dir.join("files"),
        env: base_env(project_dir),
        limits,
        writable: writable(project_dir),
    })
}
