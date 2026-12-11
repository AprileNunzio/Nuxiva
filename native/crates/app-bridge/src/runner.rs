use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::error::{LinkError, LinkResult, check};
use crate::plan::{Arg, Invocation, LocalCall, Plan, RESULT_MARK};
use crate::workspace::{read_limited, write_atomic};

pub const MAX_CAPTURE: u64 = 1 << 20;
pub const MAX_RESULT: usize = 4 << 20;
pub const MAX_REPLY: u64 = 1 << 20;
const TAIL: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

const DRAIN: Duration = Duration::from_secs(3);

fn capture(source: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut kept = Vec::new();
        if let Some(mut stream) = source {
            drop((&mut stream).take(MAX_CAPTURE).read_to_end(&mut kept));
            drop(tx.send(kept));
            drop(io::copy(&mut stream, &mut io::sink()));
        } else {
            drop(tx.send(kept));
        }
    });
    rx
}

#[cfg(unix)]
fn isolate(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

#[cfg(windows)]
fn isolate(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(any(unix, windows)))]
fn isolate(_cmd: &mut Command) {}

#[cfg(unix)]
fn kill_tree(child: &mut Child) {
    drop(
        Command::new("/bin/kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status(),
    );
    drop(child.kill());
}

#[cfg(windows)]
fn kill_tree(child: &mut Child) {
    let root =
        std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from("C:\\Windows"), PathBuf::from);
    drop(
        Command::new(root.join("System32").join("taskkill.exe"))
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status(),
    );
    drop(child.kill());
}

#[cfg(not(any(unix, windows)))]
fn kill_tree(child: &mut Child) {
    drop(child.kill());
}

fn command(run: &Invocation) -> Command {
    let mut cmd = Command::new(&run.program);
    for arg in &run.args {
        match arg {
            Arg::Plain(value) => {
                cmd.arg(value);
            }
            Arg::Keyed { key, value } => keyed(&mut cmd, key, value),
        }
    }
    cmd.current_dir(&run.cwd)
        .env_clear()
        .envs(&run.env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    isolate(&mut cmd);
    cmd
}

#[cfg(windows)]
fn keyed(cmd: &mut Command, key: &str, value: &str) {
    use std::os::windows::process::CommandExt;
    cmd.raw_arg(format!("{key}=\"{value}\""));
}

#[cfg(not(windows))]
fn keyed(cmd: &mut Command, key: &str, value: &str) {
    cmd.arg(format!("{key}={value}"));
}

fn wait(child: &mut Child, limit: Duration) -> LinkResult<i32> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|_| LinkError::Io)? {
            return Ok(status.code().unwrap_or(-1));
        }
        if start.elapsed() >= limit {
            kill_tree(child);
            drop(child.wait());
            return Err(LinkError::Timeout);
        }
        thread::sleep(Duration::from_millis(50));
    }
}

pub fn spawn(run: &Invocation) -> LinkResult<Outcome> {
    check(
        run.args.iter().all(|a| match a {
            Arg::Plain(v) => !v.contains('\0'),
            Arg::Keyed { key, value } => {
                !value.contains('"') && !key.contains('"') && !value.contains('\0')
            }
        }),
        "arg",
    )?;
    let mut child = command(run)
        .spawn()
        .map_err(|_| LinkError::Missing("app.start"))?;
    let out = capture(child.stdout.take());
    let err = capture(child.stderr.take());
    let code = wait(&mut child, Duration::from_secs(run.timeout_seconds));
    let stdout = out.recv_timeout(DRAIN).unwrap_or_default();
    let stderr = err.recv_timeout(DRAIN).unwrap_or_default();
    Ok(Outcome {
        code: code?,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    })
}

fn tail(text: &str) -> String {
    let start = text.len().saturating_sub(TAIL);
    let cut = (start..=text.len())
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(text.len());
    text.get(cut..)
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

#[must_use]
pub fn marked(stdout: &str) -> Option<Value> {
    stdout
        .lines()
        .rev()
        .find_map(|line| line.trim_end().strip_prefix(RESULT_MARK))
        .and_then(|raw| serde_json::from_str(raw).ok())
}

fn copy(from: &Path, to: &Path) -> LinkResult<()> {
    let meta = fs::symlink_metadata(from).map_err(|_| LinkError::Missing("import.source"))?;
    check(meta.is_file(), "import.source")?;
    let parent = to.parent().ok_or(LinkError::Io)?;
    fs::create_dir_all(parent).map_err(|_| LinkError::Io)?;
    let mut source = File::open(from).map_err(|_| LinkError::Io)?;
    let mut target = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)
        .map_err(|_| LinkError::Denied("import.exists"))?;
    let limit = meta.len();
    let copied =
        io::copy(&mut (&mut source).take(limit), &mut target).map_err(|_| LinkError::Io)?;
    target.sync_all().map_err(|_| LinkError::Io)?;
    check(copied == limit, "import.changed")
}

pub fn call_local(call: &LocalCall, timeout: Duration) -> LinkResult<Value> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, call.port));
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|_| LinkError::Missing("app.listener"))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|_| LinkError::Io)?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|_| LinkError::Io)?;
    let head = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        call.port,
        call.body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(call.body.as_bytes()))
        .map_err(|_| LinkError::Io)?;
    let mut raw = Vec::new();
    (&mut stream)
        .take(MAX_REPLY.saturating_add(1))
        .read_to_end(&mut raw)
        .map_err(|_| LinkError::Io)?;
    check(
        u64::try_from(raw.len()).unwrap_or(u64::MAX) <= MAX_REPLY,
        "reply.size",
    )?;
    let text = String::from_utf8(raw).map_err(|_| LinkError::Malformed)?;
    let (head, body) = text.split_once("\r\n\r\n").ok_or(LinkError::Malformed)?;
    check(
        head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200"),
        "reply.status",
    )?;
    check(
        !head
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked"),
        "reply.chunked",
    )?;
    serde_json::from_str(body).map_err(|_| LinkError::Malformed)
}

fn shown(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| p.display().to_string()).collect()
}

pub fn execute(plan: &Plan) -> LinkResult<Value> {
    for write in &plan.writes {
        write_atomic(&write.path, &write.bytes)?;
    }
    for dir in &plan.dirs {
        fs::create_dir_all(dir).map_err(|_| LinkError::Io)?;
    }
    for (from, to) in &plan.copies {
        copy(from, to)?;
    }
    let mut report = Map::new();
    report.insert("status".into(), json!("success"));
    report.insert(
        "written".into(),
        json!(shown(
            &plan
                .writes
                .iter()
                .map(|w| w.path.clone())
                .collect::<Vec<_>>()
        )),
    );
    report.insert(
        "copied".into(),
        json!(shown(
            &plan
                .copies
                .iter()
                .map(|(_, to)| to.clone())
                .collect::<Vec<_>>()
        )),
    );
    report.insert("notes".into(), json!(plan.notes));
    report.insert("info".into(), plan.info.clone());
    if let Some(call) = &plan.call {
        report.insert("reply".into(), call_local(call, Duration::from_secs(15))?);
    }
    if let Some(run) = &plan.run {
        if let Some(file) = &plan.result_file {
            drop(fs::remove_file(file));
        }
        let outcome = spawn(run)?;
        report.insert("exit_code".into(), json!(outcome.code));
        report.insert("stdout_tail".into(), json!(tail(&outcome.stdout)));
        report.insert("stderr_tail".into(), json!(tail(&outcome.stderr)));
        let result = match &plan.result_file {
            Some(file) => read_limited(file, MAX_RESULT)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok()),
            None => marked(&outcome.stdout),
        };
        if let Some(result) = result {
            report.insert("result".into(), result);
        }
        let refused = report
            .get("result")
            .and_then(|r| r.get("ok"))
            .and_then(Value::as_bool)
            == Some(false);
        if outcome.code != 0 || refused {
            report.insert("status".into(), json!("error"));
            report.insert(
                "error".into(),
                json!(if refused {
                    "app.error.refused".to_owned()
                } else {
                    LinkError::Failed(outcome.code).to_string()
                }),
            );
        }
    }
    let missing: Vec<String> = plan
        .expect
        .iter()
        .filter(|p| !p.exists())
        .map(|p| p.display().to_string())
        .collect();
    if !missing.is_empty() {
        report.insert("status".into(), json!("error"));
        report.insert("error".into(), json!("app.error.missing.outputs"));
        report.insert("missing".into(), json!(missing));
    }
    Ok(Value::Object(report))
}
