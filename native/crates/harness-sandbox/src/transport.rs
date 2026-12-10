use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use harness_core::{HarnessError, HarnessResult};

pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait Transport {
    fn send(&self, request: &Request) -> HarnessResult<Response>;
}

#[derive(Debug, Clone)]
pub struct UnixTransport {
    socket: PathBuf,
    timeout: Duration,
}

fn fail(message: &str) -> HarnessError {
    HarnessError::Executor(message.to_owned())
}

fn clean(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| (0x21..=0x7e).contains(&b) || b == b' ')
}

impl UnixTransport {
    pub fn new(socket: &Path, timeout: Duration) -> HarnessResult<Self> {
        if !socket.is_absolute() || timeout.is_zero() || timeout > Duration::from_mins(10) {
            return Err(fail("invalid broker socket settings"));
        }
        Ok(Self {
            socket: socket.to_path_buf(),
            timeout,
        })
    }
}

fn render(request: &Request) -> HarnessResult<Vec<u8>> {
    let method_ok = matches!(request.method.as_str(), "GET" | "POST");
    let path_ok =
        request.path.starts_with('/') && clean(&request.path) && !request.path.contains(' ');
    let headers_ok = request
        .headers
        .iter()
        .all(|(k, v)| clean(k) && !k.contains(':') && !v.contains(['\r', '\n']));
    if !method_ok || !path_ok || !headers_ok {
        return Err(fail("malformed broker request"));
    }
    let mut head = format!(
        "{} {} HTTP/1.1\r\nHost: broker\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        request.method,
        request.path,
        request.body.len()
    );
    for (name, value) in &request.headers {
        head.push_str(name);
        head.push_str(": ");
        head.push_str(value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let mut out = head.into_bytes();
    out.extend_from_slice(&request.body);
    Ok(out)
}

fn parse(raw: &[u8]) -> HarnessResult<Response> {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| fail("truncated broker response"))?;
    if split > MAX_HEADER_BYTES {
        return Err(fail("oversized broker headers"));
    }
    let head = std::str::from_utf8(raw.get(..split).unwrap_or_default())
        .map_err(|_| fail("malformed broker headers"))?;
    let body = raw.get(split.saturating_add(4)..).unwrap_or_default();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.strip_prefix("HTTP/1."))
        .and_then(|rest| rest.get(2..5))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| fail("malformed broker status"))?;
    let mut length: Option<usize> = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err(fail("malformed broker headers"));
        };
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(fail("unsupported broker encoding"));
        }
        if name.eq_ignore_ascii_case("content-length") {
            let parsed = value
                .trim()
                .parse::<usize>()
                .map_err(|_| fail("bad content length"))?;
            if length.replace(parsed).is_some() {
                return Err(fail("duplicate content length"));
            }
        }
    }
    let expected = length.ok_or_else(|| fail("missing content length"))?;
    if body.len() != expected {
        return Err(fail("broker body length mismatch"));
    }
    Ok(Response {
        status,
        body: body.to_vec(),
    })
}

impl Transport for UnixTransport {
    fn send(&self, request: &Request) -> HarnessResult<Response> {
        let payload = render(request)?;
        let mut stream =
            UnixStream::connect(&self.socket).map_err(|_| fail("broker unreachable"))?;
        stream
            .set_read_timeout(Some(self.timeout))
            .and_then(|()| stream.set_write_timeout(Some(self.timeout)))
            .map_err(|_| fail("broker socket setup failed"))?;
        stream
            .write_all(&payload)
            .map_err(|_| fail("broker write failed"))?;
        let limit = u64::try_from(MAX_RESPONSE_BYTES.saturating_add(1)).unwrap_or(u64::MAX);
        let mut raw = Vec::new();
        stream
            .take(limit)
            .read_to_end(&mut raw)
            .map_err(|_| fail("broker read failed"))?;
        if raw.len() > MAX_RESPONSE_BYTES {
            return Err(fail("oversized broker response"));
        }
        parse(&raw)
    }
}
