use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use solar_domain::{SolarError, SolarResult};

use crate::csrf::CsrfGuard;
use crate::headers::origin_allowed;
use crate::http::{MAX_HEAD_BYTES, Request, parse_request, render};
use crate::limiter::AttemptLimiter;

const IO_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct Console {
    pub csrf: CsrfGuard,
    pub limiter: AttemptLimiter,
    pub origins: Vec<String>,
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

fn read_head(stream: &mut TcpStream) -> SolarResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(512);
    let mut chunk = [0u8; 512];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream
            .read(&mut chunk)
            .map_err(|e| SolarError::io("solar.error.console.read", &e))?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
        if buf.len() > MAX_HEAD_BYTES {
            return Err(SolarError::limit("solar.error.console.head_size"));
        }
    }
    Ok(buf)
}

pub fn serve_one(listener: &TcpListener, console: &mut Console, now_ms: u64) -> SolarResult<()> {
    let (mut stream, peer) = listener
        .accept()
        .map_err(|e| SolarError::io("solar.error.console.accept", &e))?;
    for set in [
        stream.set_read_timeout(Some(IO_TIMEOUT)),
        stream.set_write_timeout(Some(IO_TIMEOUT)),
    ] {
        set.map_err(|e| SolarError::io("solar.error.console.timeout", &e))?;
    }
    let reply = match read_head(&mut stream) {
        Ok(head) => console.handle(&peer.ip().to_string(), now_ms, &head),
        Err(e) => render(400, "Bad Request", &format!(r#"{{"error":"{}"}}"#, e.key())),
    };
    stream
        .write_all(&reply)
        .map_err(|e| SolarError::io("solar.error.console.write", &e))
}
