use solar_domain::{SolarError, SolarResult};

pub const MAX_HEAD_BYTES: usize = 8 * 1024;
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub origin: Option<String>,
    pub csrf: Option<String>,
    pub session: Option<String>,
    pub invite: Option<String>,
    pub body: Vec<u8>,
}

fn safe_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() <= 256
        && !path.contains("..")
        && !path.contains("//")
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
}

pub fn parse_request(raw: &[u8]) -> SolarResult<Request> {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(raw.len(), |p| p.saturating_add(4));
    let (head, body) = raw.split_at(split);
    if head.len() > MAX_HEAD_BYTES {
        return Err(SolarError::limit("solar.error.console.head_size"));
    }
    let text = core::str::from_utf8(head)
        .map_err(|_| SolarError::invalid("solar.error.console.encoding"))?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, path, version) = (first.next(), first.next(), first.next());
    let (Some(method), Some(path), Some("HTTP/1.1")) = (method, path, version) else {
        return Err(SolarError::invalid("solar.error.console.request_line"));
    };
    if !matches!(method, "GET" | "POST") || !safe_path(path) {
        return Err(SolarError::invalid("solar.error.console.request_line"));
    }
    let mut request = Request {
        method: method.to_owned(),
        path: path.to_owned(),
        origin: None,
        csrf: None,
        session: None,
        invite: None,
        body: Vec::new(),
    };
    let mut declared = 0usize;
    for line in lines.take_while(|l| !l.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            return Err(SolarError::invalid("solar.error.console.header"));
        };
        let value = value.trim().to_owned();
        match name.to_ascii_lowercase().as_str() {
            "origin" => request.origin = Some(value),
            "x-csrf-token" => request.csrf = Some(value),
            "x-session" => request.session = Some(value),
            "x-invite" => request.invite = Some(value),
            "content-length" => {
                declared = value
                    .parse()
                    .map_err(|_| SolarError::invalid("solar.error.console.content_length"))?;
            }
            _ => {}
        }
    }
    if declared > MAX_BODY_BYTES {
        return Err(SolarError::limit("solar.error.console.body_size"));
    }
    if body.len() < declared {
        return Err(SolarError::invalid("solar.error.console.body_truncated"));
    }
    request.body = body.get(..declared).unwrap_or_default().to_vec();
    Ok(request)
}

#[must_use]
pub fn render(status: u16, reason: &str, body: &str) -> Vec<u8> {
    render_typed(status, reason, "application/json", body)
}

#[must_use]
pub fn render_typed(status: u16, reason: &str, content_type: &str, body: &str) -> Vec<u8> {
    let mut out = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (name, value) in crate::headers::SECURITY_HEADERS {
        out.push_str(name);
        out.push_str(": ");
        out.push_str(value);
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    out.push_str(body);
    out.into_bytes()
}

#[must_use]
pub fn render_bytes(content_type: &str, body: &[u8], immutable: bool) -> Vec<u8> {
    let cache = if immutable {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let mut out = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: {cache}\r\n",
        body.len()
    );
    for (name, value) in crate::headers::SECURITY_HEADERS {
        if name != "Cache-Control" {
            out.push_str(name);
            out.push_str(": ");
            out.push_str(value);
            out.push_str("\r\n");
        }
    }
    out.push_str("\r\n");
    let mut bytes = out.into_bytes();
    bytes.extend_from_slice(body);
    bytes
}
