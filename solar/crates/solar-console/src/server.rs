use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use solar_domain::{SolarError, SolarResult};

use crate::csrf::CsrfGuard;
use crate::headers::origin_allowed;
use crate::http::{MAX_BODY_BYTES, MAX_HEAD_BYTES, Request, parse_request, render};
use crate::limiter::AttemptLimiter;

const IO_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct Console {
    pub csrf: CsrfGuard,
    pub limiter: AttemptLimiter,
    pub origins: Vec<String>,
}

pub trait Handler {
    fn handle(&mut self, peer: &str, now_ms: u64, head: &[u8]) -> Vec<u8>;
}

impl Handler for Console {
    fn handle(&mut self, peer: &str, now_ms: u64, head: &[u8]) -> Vec<u8> {
        Self::handle(self, peer, now_ms, head)
    }
}

impl Console {
    pub fn handle(&mut self, peer: &str, now_ms: u64, head: &[u8]) -> Vec<u8> {
        if self.limiter.hit(peer, now_ms).is_err() {
            return render(
                429,
                "Too Many Requests",
                r#"{"error":"solar.error.console.rate_limited"}"#,
            );
        }
        let request = match parse_request(head) {
            Ok(r) => r,
            Err(e) => return render(400, "Bad Request", &format!(r#"{{"error":"{}"}}"#, e.key())),
        };
        self.route(&request)
    }

    fn route(&self, request: &Request) -> Vec<u8> {
        if request.method == "POST" && !self.post_allowed(request) {
            return render(403, "Forbidden", r#"{"error":"solar.error.console.csrf"}"#);
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/health") => render(200, "OK", r#"{"status":"ok"}"#),
            _ => render(
                404,
                "Not Found",
                r#"{"error":"solar.error.console.not_found"}"#,
            ),
        }
    }

    fn post_allowed(&self, request: &Request) -> bool {
        let origins: Vec<&str> = self.origins.iter().map(String::as_str).collect();
        let origin_ok = request
            .origin
            .as_deref()
            .is_some_and(|o| origin_allowed(o, &origins));
        let csrf_ok = matches!((&request.session, &request.csrf), (Some(s), Some(t)) if self.csrf.verify(s, t).is_ok());
        origin_ok && csrf_ok
    }
}

fn header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|p| p.saturating_add(4))
}

fn declared_length(head: &[u8]) -> usize {
    core::str::from_utf8(head)
        .ok()
        .and_then(|text| {
            text.split("\r\n").find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse().ok())
                    .flatten()
            })
        })
        .unwrap_or(0)
}

fn read_request<S: Read>(stream: &mut S) -> SolarResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(512);
    let mut chunk = [0u8; 512];
    let mut needed: Option<usize> = None;
    loop {
        if needed.is_none() {
            if let Some(end) = header_end(&buf) {
                let length = declared_length(buf.get(..end).unwrap_or_default());
                if length > MAX_BODY_BYTES {
                    return Err(SolarError::limit("solar.error.console.body_size"));
                }
                needed = Some(end.saturating_add(length));
            } else if buf.len() > MAX_HEAD_BYTES {
                return Err(SolarError::limit("solar.error.console.head_size"));
            }
        }
        if needed.is_some_and(|n| buf.len() >= n) {
            return Ok(buf);
        }
        let n = stream
            .read(&mut chunk)
            .map_err(|e| SolarError::io("solar.error.console.read", &e))?;
        if n == 0 {
            return Ok(buf);
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
    }
}

pub fn serve_stream<S: Read + Write, H: Handler>(
    stream: &mut S,
    peer_ip: &str,
    console: &mut H,
    now_ms: u64,
) -> SolarResult<()> {
    let reply = match read_request(stream) {
        Ok(raw) => console.handle(peer_ip, now_ms, &raw),
        Err(e) => render(400, "Bad Request", &format!(r#"{{"error":"{}"}}"#, e.key())),
    };
    stream
        .write_all(&reply)
        .and_then(|()| stream.flush())
        .map_err(|e| SolarError::io("solar.error.console.write", &e))
}

pub fn set_timeouts(stream: &TcpStream) -> SolarResult<()> {
    for set in [
        stream.set_read_timeout(Some(IO_TIMEOUT)),
        stream.set_write_timeout(Some(IO_TIMEOUT)),
    ] {
        set.map_err(|e| SolarError::io("solar.error.console.timeout", &e))?;
    }
    Ok(())
}

pub fn serve_one<H: Handler>(
    listener: &TcpListener,
    console: &mut H,
    now_ms: u64,
) -> SolarResult<()> {
    let (mut stream, peer) = listener
        .accept()
        .map_err(|e| SolarError::io("solar.error.console.accept", &e))?;
    set_timeouts(&stream)?;
    serve_stream(&mut stream, &peer.ip().to_string(), console, now_ms)
}
