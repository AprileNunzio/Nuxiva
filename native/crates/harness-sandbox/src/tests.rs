use std::cell::RefCell;
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::time::Duration;

use harness_core::{Component, Executor, Harness, HarnessError};

use super::*;

struct Canned {
    status: u16,
    body: String,
    seen: RefCell<Vec<Request>>,
}

impl Canned {
    fn ok(stdout: &str, strength: u8) -> Self {
        let body = serde_json::json!({
            "exit_code": 0, "stdout": stdout, "stderr": "", "timed_out": false,
            "oom_killed": false, "backend": "gvisor", "strength": strength,
            "duration_ms": 5, "artifacts": {}, "artifacts_truncated": false, "egress_denied": []
        })
        .to_string();
        Self {
            status: 200,
            body,
            seen: RefCell::new(Vec::new()),
        }
    }
}

impl Transport for &Canned {
    fn send(&self, request: &Request) -> harness_core::HarnessResult<Response> {
        self.seen.borrow_mut().push(request.clone());
        Ok(Response {
            status: self.status,
            body: self.body.clone().into_bytes(),
        })
    }
}

fn harness() -> Harness {
    let mut h = Harness::new();
    h.set(Component::Memory, "glossary", "terms").expect("set");
    h
}

fn executor(canned: &Canned, strength: u8) -> SandboxExecutor<&Canned> {
    SandboxExecutor::new(
        canned,
        "k3y-value",
        "print('SCORE 1')",
        Limits::default(),
        strength,
    )
    .expect("executor")
    .with_clock(|| 1_700_000_000)
}

#[test]
fn signature_matches_broker_reference_vector() {
    let sig = sign(
        "k3y-value",
        "post",
        "/v1/execute",
        1_700_000_000,
        br#"{"a":1}"#,
    )
    .expect("sign");
    assert_eq!(
        sig,
        "d54c23b53baa44793103a378cb40e174c098cdbbb796546fe424dceaa1d91b2f"
    );
    assert!(sign("000", "POST", "/", 1, b"").is_err());
    assert!(sign("", "POST", "/", 1, b"").is_err());
}

#[test]
fn executes_signed_request_without_network() {
    let canned = Canned::ok("noise\nSCORE 640\n", 2);
    let trace = executor(&canned, 2)
        .execute(&harness(), "task")
        .expect("trace");
    assert_eq!(trace.score, 640);
    let seen = canned.seen.borrow();
    let request = seen.first().expect("request");
    assert_eq!(request.path, EXECUTE_PATH);
    let spec: serde_json::Value = serde_json::from_slice(&request.body).expect("json");
    assert_eq!(spec["network"], "none");
    assert_eq!(spec["egress_hosts"], serde_json::json!([]));
    assert!(spec["inputs"]["harness.json"].is_string());
    let expected = sign(
        "k3y-value",
        "POST",
        EXECUTE_PATH,
        1_700_000_000,
        &request.body,
    )
    .expect("sign");
    assert!(
        request
            .headers
            .contains(&(SIGNATURE_HEADER.to_owned(), expected))
    );
}

#[test]
fn rejects_weak_isolation_failures_and_bad_scores() {
    let weak = Canned::ok("SCORE 10", 1);
    assert!(executor(&weak, 2).execute(&harness(), "t").is_err());
    let none = Canned::ok("no score here", 3);
    assert!(executor(&none, 2).execute(&harness(), "t").is_err());
    let big = Canned::ok("SCORE 1001", 3);
    assert!(executor(&big, 2).execute(&harness(), "t").is_err());
    let mut bad = Canned::ok("SCORE 5", 3);
    bad.status = 503;
    assert!(matches!(
        executor(&bad, 2).execute(&harness(), "t"),
        Err(HarnessError::Executor(_))
    ));
    let mut timed = Canned::ok("SCORE 5", 3);
    timed.body = timed
        .body
        .replace("\"timed_out\":false", "\"timed_out\":true");
    assert!(executor(&timed, 2).execute(&harness(), "t").is_err());
}

#[test]
fn constructor_validates_inputs() {
    let canned = Canned::ok("SCORE 1", 3);
    assert!(SandboxExecutor::new(&canned, "0000", "x", Limits::default(), 1).is_err());
    assert!(SandboxExecutor::new(&canned, "k", " ", Limits::default(), 1).is_err());
    assert!(SandboxExecutor::new(&canned, "k", "x", Limits::default(), 4).is_err());
    let limits = Limits {
        wall_seconds: 301,
        ..Limits::default()
    };
    assert!(SandboxExecutor::new(&canned, "k", "x", limits, 1).is_err());
    assert!(!format!("{:?}", executor(&canned, 1)).contains("k3y-value"));
}

fn socket_path(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    std::env::temp_dir().join(format!("hs-{tag}-{}-{nanos}.sock", std::process::id()))
}

fn serve(path: PathBuf, reply: Vec<u8>) -> std::thread::JoinHandle<Vec<u8>> {
    let listener = UnixListener::bind(&path).expect("bind");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut buf = vec![0u8; 65536];
        let n = stream.read(&mut buf).expect("read");
        buf.truncate(n);
        stream.write_all(&reply).expect("write");
        let _ = std::fs::remove_file(&path);
        buf
    })
}

#[test]
fn unix_transport_roundtrip_and_strict_parsing() {
    let path = socket_path("ok");
    let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}".to_vec();
    let handle = serve(path.clone(), reply);
    let transport = UnixTransport::new(&path, Duration::from_secs(5)).expect("transport");
    let request = Request {
        method: "POST".into(),
        path: "/v1/execute".into(),
        headers: vec![("X-Test".into(), "1".into())],
        body: b"hello".to_vec(),
    };
    let response = transport.send(&request).expect("send");
    assert_eq!(
        (response.status, response.body.as_slice()),
        (200, b"{}".as_slice())
    );
    let raw = String::from_utf8(handle.join().expect("join")).expect("utf8");
    assert!(raw.starts_with("POST /v1/execute HTTP/1.1\r\n"));
    assert!(raw.ends_with("hello"));

    let chunked = socket_path("chunk");
    let handle = serve(
        chunked.clone(),
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n".to_vec(),
    );
    let transport = UnixTransport::new(&chunked, Duration::from_secs(5)).expect("transport");
    assert!(transport.send(&request).is_err());
    handle.join().expect("join");

    let injected = Request {
        headers: vec![("X".into(), "a\r\nB: c".into())],
        ..request
    };
    assert!(transport.send(&injected).is_err());
    assert!(
        UnixTransport::new(
            std::path::Path::new("relative.sock"),
            Duration::from_secs(1)
        )
        .is_err()
    );
}
