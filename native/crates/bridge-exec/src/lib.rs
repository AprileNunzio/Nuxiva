#![forbid(unsafe_code)]

use std::fmt;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const PASSTHROUGH_ENV: &[&str] = &[
    "SystemRoot",
    "TEMP",
    "TMP",
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "LANG",
];
const POLL: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecError {
    Empty,
    Spawn,
    Wait,
    Timeout,
    Failed,
    Output,
}

impl ExecError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Empty => "exec.error.empty",
            Self::Spawn => "exec.error.spawn",
            Self::Wait => "exec.error.wait",
            Self::Timeout => "exec.error.timeout",
            Self::Failed => "exec.error.failed",
            Self::Output => "exec.error.output",
        }
    }
}

impl fmt::Display for ExecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for ExecError {}

pub type ExecResult<T> = Result<T, ExecError>;

pub fn run(argv: &[String], cwd: &Path, wall: Duration) -> ExecResult<i32> {
    let (program, args) = argv.split_first().ok_or(ExecError::Empty)?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for key in PASSTHROUGH_ENV {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let mut child = command.spawn().map_err(|_| ExecError::Spawn)?;
    let start = Instant::now();
    loop {
        match child.try_wait().map_err(|_| ExecError::Wait)? {
            Some(status) => return Ok(status.code().unwrap_or(-1)),
            None if start.elapsed() >= wall => {
                drop(child.kill());
                drop(child.wait());
                return Err(ExecError::Timeout);
            }
            None => thread::sleep(POLL),
        }
    }
}

pub fn produced(dir: &Path, max_bytes: u64) -> ExecResult<Vec<String>> {
    let mut names = Vec::new();
    let mut total: u64 = 0;
    for entry in fs::read_dir(dir).map_err(|_| ExecError::Output)? {
        let entry = entry.map_err(|_| ExecError::Output)?;
        let meta = entry.metadata().map_err(|_| ExecError::Output)?;
        if !meta.is_file() {
            continue;
        }
        total = total.saturating_add(meta.len());
        if total > max_bytes {
            return Err(ExecError::Output);
        }
        if let Some(name) = entry.file_name().to_str() {
            names.push(name.to_owned());
        }
    }
    names.sort_unstable();
    Ok(names)
}

pub fn run_checked(argv: &[String], cwd: &Path, wall: Duration) -> ExecResult<()> {
    match run(argv, cwd, wall)? {
        0 => Ok(()),
        _ => Err(ExecError::Failed),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nuxiva-exec-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn empty_and_missing_programs_are_typed_errors() {
        let dir = scratch("a");
        assert_eq!(
            run(&[], &dir, Duration::from_secs(1)),
            Err(ExecError::Empty)
        );
        let missing = vec!["definitely-not-a-real-binary-xyz".to_owned()];
        assert_eq!(
            run(&missing, &dir, Duration::from_secs(1)),
            Err(ExecError::Spawn)
        );
    }

    #[test]
    fn produced_lists_files_and_enforces_size() {
        let dir = scratch("b");
        fs::write(dir.join("b.png"), [0_u8; 10]).expect("w");
        fs::write(dir.join("a.png"), [0_u8; 10]).expect("w");
        assert_eq!(produced(&dir, 100).expect("list"), vec!["a.png", "b.png"]);
        assert_eq!(produced(&dir, 15), Err(ExecError::Output));
    }

    #[test]
    fn runs_the_current_test_binary_and_reports_exit_code() {
        let dir = scratch("c");
        let exe = std::env::current_exe()
            .expect("exe")
            .to_string_lossy()
            .into_owned();
        let argv = vec![exe, "--list".to_owned()];
        assert_eq!(run(&argv, &dir, Duration::from_secs(60)).expect("run"), 0);
        let bad = vec![argv[0].clone(), "--definitely-unknown-flag".to_owned()];
        assert_eq!(
            run_checked(&bad, &dir, Duration::from_secs(60)),
            Err(ExecError::Failed)
        );
    }
}
