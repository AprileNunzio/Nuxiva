use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

use solar_domain::{SolarError, SolarResult};

pub const MAX_RESPONSE: usize = 4 * 1024 * 1024;

pub fn allowed(addr: &SocketAddr, extra: &[IpAddr]) -> bool {
    addr.ip().is_loopback() || extra.contains(&addr.ip())
}

fn split(raw: &[u8]) -> SolarResult<(u16, &[u8])> {
    let end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or(SolarError::invalid("solar.error.ollama.response"))?;
    let head = raw
        .get(..end)
        .ok_or(SolarError::invalid("solar.error.ollama.response"))?;
    let body = raw
        .get(end.saturating_add(4)..)
        .ok_or(SolarError::invalid("solar.error.ollama.response"))?;
    let line = core::str::from_utf8(head)
        .map_err(|_| SolarError::invalid("solar.error.ollama.response"))?
        .lines()
        .next()
        .unwrap_or_default();
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or(SolarError::invalid("solar.error.ollama.response"))?;
    Ok((status, body))
}

pub fn post_json(
    addr: SocketAddr,
    extra: &[IpAddr],
    path: &str,
    body: &[u8],
    timeout: Duration,
) -> SolarResult<Vec<u8>> {
    if !allowed(&addr, extra) {
        return Err(SolarError::denied("solar.error.ollama.host"));
    }
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| SolarError::io("solar.error.ollama.connect", &e))?;
    stream
        .set_read_timeout(Some(timeout))
        .and_then(|()| stream.set_write_timeout(Some(timeout)))
        .map_err(|e| SolarError::io("solar.error.ollama.connect", &e))?;
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .map_err(|e| SolarError::io("solar.error.ollama.write", &e))?;
    let mut raw = Vec::new();
    let limit = u64::try_from(MAX_RESPONSE).unwrap_or(u64::MAX);
    stream
        .take(limit.saturating_add(1))
        .read_to_end(&mut raw)
        .map_err(|e| SolarError::io("solar.error.ollama.read", &e))?;
    if raw.len() > MAX_RESPONSE {
        return Err(SolarError::limit("solar.error.ollama.too_large"));
    }
    let (status, payload) = split(&raw)?;
    if status != 200 {
        return Err(
            SolarError::invalid("solar.error.ollama.status").with_detail(status.to_string())
        );
    }
    Ok(payload.to_vec())
}
