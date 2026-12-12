use std::io::Write;
use std::time::Duration;

use nuxiva_cam_net::{LIMIT, Target, connect, read_limited};
use nuxiva_cam_proto::{CamError, CamResult};

#[derive(Debug, Clone, Copy)]
pub struct HttpRequest<'a> {
    pub path: &'a str,
    pub body: &'a str,
    pub authorization: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub challenges: Vec<String>,
    pub body: String,
}

pub trait Http {
    fn post(&self, target: Target, request: &HttpRequest<'_>) -> CamResult<HttpResponse>;
}

#[derive(Debug, Clone, Copy)]
pub struct StdHttp {
    pub timeout: Duration,
}

impl Default for StdHttp {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(4),
        }
    }
}

fn path_ok(path: &str) -> bool {
    path.starts_with('/') && path.len() <= 512 && path.bytes().all(|b| b.is_ascii_graphic())
}

fn header_ok(value: &str) -> bool {
    value.len() <= 1024 && !value.bytes().any(|b| b == b'\r' || b == b'\n')
}

fn dechunk(raw: &[u8]) -> CamResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut rest = raw;
    loop {
        let line_end = rest
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or(CamError::BadResponse)?;
        let size_text = std::str::from_utf8(rest.get(..line_end).ok_or(CamError::BadResponse)?)
            .map_err(|_| CamError::BadResponse)?;
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| CamError::BadResponse)?;
        let start = line_end.saturating_add(2);
        if size == 0 {
            return Ok(out);
        }
        let end = start.saturating_add(size);
        out.extend_from_slice(rest.get(start..end).ok_or(CamError::BadResponse)?);
        rest = rest
            .get(end.saturating_add(2)..)
            .ok_or(CamError::BadResponse)?;
    }
}

fn parse(raw: &[u8]) -> CamResult<HttpResponse> {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or(CamError::BadResponse)?;
    let head = std::str::from_utf8(raw.get(..split).ok_or(CamError::BadResponse)?)
        .map_err(|_| CamError::BadResponse)?;
    let body_raw = raw
        .get(split.saturating_add(4)..)
        .ok_or(CamError::BadResponse)?;
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or(CamError::BadResponse)?;
    let mut challenges = Vec::new();
    let mut chunked = false;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let lower = name.trim().to_ascii_lowercase();
        if lower == "www-authenticate" {
            challenges.push(value.trim().to_owned());
        } else if lower == "transfer-encoding" && value.to_ascii_lowercase().contains("chunked") {
            chunked = true;
        }
    }
    let body = if chunked {
        dechunk(body_raw)?
    } else {
        body_raw.to_vec()
    };
    Ok(HttpResponse {
        status,
        challenges,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

impl Http for StdHttp {
    fn post(&self, target: Target, request: &HttpRequest<'_>) -> CamResult<HttpResponse> {
        if !path_ok(request.path) || request.authorization.is_some_and(|a| !header_ok(a)) {
            return Err(CamError::InvalidInput);
        }
        let mut stream = connect(target, self.timeout)?;
        let auth = request
            .authorization
            .map(|a| format!("Authorization: {a}\r\n"))
            .unwrap_or_default();
        let message = format!(
            "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/soap+xml; charset=utf-8\r\n\
Content-Length: {}\r\nConnection: close\r\n{auth}\r\n{}",
            request.path,
            target.addr(),
            request.body.len(),
            request.body
        );
        stream
            .write_all(message.as_bytes())
            .map_err(|_| CamError::NetUnreachable)?;
        let raw = read_limited(&mut stream, LIMIT)?;
        parse(&raw)
    }
}
