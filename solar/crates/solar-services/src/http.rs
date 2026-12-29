use solar_console::SECURITY_HEADERS;
use solar_domain::{SolarError, SolarResult};

pub const MAX_HEAD_BYTES: usize = 8 * 1024;
pub const MAX_BODY_BYTES: usize = 2 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub origin: Option<String>,
    pub host: Option<String>,
    pub cookie: Option<String>,
    pub csrf: Option<String>,
    pub language: Option<String>,
    pub fetch_site: Option<String>,
    pub length: usize,
    pub body: Vec<u8>,
}

fn safe_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() <= 128
        && !path.contains("..")
        && !path.contains("//")
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
}

pub fn parse_head(head: &[u8]) -> SolarResult<Request> {
    if head.len() > MAX_HEAD_BYTES {
        return Err(SolarError::limit("solar.error.services.head_size"));
    }
    let text = core::str::from_utf8(head)
        .map_err(|_| SolarError::invalid("solar.error.services.encoding"))?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, path, version) = (first.next(), first.next(), first.next());
    let (Some(method), Some(path), Some("HTTP/1.1")) = (method, path, version) else {
        return Err(SolarError::invalid("solar.error.services.request_line"));
    };
    if !matches!(method, "GET" | "POST") || !safe_path(path) {
        return Err(SolarError::invalid("solar.error.services.request_line"));
    }
    let mut request = Request {
        method: method.to_owned(),
        path: path.to_owned(),
        ..Request::default()
    };
    let mut seen = std::collections::BTreeSet::new();
    for line in lines.take_while(|l| !l.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            return Err(SolarError::invalid("solar.error.services.header"));
        };
        if line.chars().any(|c| c.is_control() && c != '\t')
            || name.is_empty()
            || name.contains(' ')
        {
            return Err(SolarError::invalid("solar.error.services.header"));
        }
        let value = value.trim().to_owned();
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "host" | "origin" | "cookie" | "content-length"
        ) && !seen.insert(lower.clone())
        {
            return Err(SolarError::invalid("solar.error.services.header"));
        }
        match lower.as_str() {
            "origin" => request.origin = Some(value),
            "host" => request.host = Some(value),
            "cookie" => request.cookie = Some(value),
            "x-csrf-token" => request.csrf = Some(value),
            "accept-language" => request.language = Some(value),
            "sec-fetch-site" => request.fetch_site = Some(value),
            "content-length" => {
                request.length = value
                    .parse::<usize>()
                    .map_err(|_| SolarError::invalid("solar.error.services.length"))?;
                if request.length > MAX_BODY_BYTES {
                    return Err(SolarError::limit("solar.error.services.body_size"));
                }
            }
            "transfer-encoding" => {
                return Err(SolarError::invalid("solar.error.services.encoding"));
            }
            _ => {}
        }
    }
    Ok(request)
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub reason: &'static str,
    pub content_type: &'static str,
    pub cookies: Vec<String>,
    pub location: Option<&'static str>,
    pub body: String,
}

impl Response {
    #[must_use]
    pub const fn new(
        status: u16,
        reason: &'static str,
        content_type: &'static str,
        body: String,
    ) -> Self {
        Self {
            status,
            reason,
            content_type,
            cookies: Vec::new(),
            location: None,
            body,
        }
    }

    #[must_use]
    pub fn html(body: String) -> Self {
        Self::new(200, "OK", "text/html; charset=utf-8", body)
    }

    #[must_use]
    pub fn json(status: u16, reason: &'static str, body: String) -> Self {
        Self::new(status, reason, "application/json", body)
    }

    #[must_use]
    pub fn error(status: u16, reason: &'static str, key: &str) -> Self {
        Self::json(status, reason, format!(r#"{{"error":"{key}"}}"#))
    }

    #[must_use]
    pub fn redirect(location: &'static str) -> Self {
        let mut response = Self::new(303, "See Other", "text/plain", String::new());
        response.location = Some(location);
        response
    }

    #[must_use]
    pub fn with_cookie(mut self, cookie: String) -> Self {
        self.cookies.push(cookie);
        self
    }

    #[must_use]
    pub fn render(&self) -> Vec<u8> {
        let mut out = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.status,
            self.reason,
            self.content_type,
            self.body.len()
        );
        if let Some(location) = self.location {
            out.push_str("Location: ");
            out.push_str(location);
            out.push_str("\r\n");
        }
        for cookie in &self.cookies {
            out.push_str("Set-Cookie: ");
            out.push_str(cookie);
            out.push_str("\r\n");
        }
        for (name, value) in SECURITY_HEADERS {
            let value = if name == "Referrer-Policy" {
                "same-origin"
            } else {
                value
            };
            out.push_str(name);
            out.push_str(": ");
            out.push_str(value);
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
        out.push_str(&self.body);
        out.into_bytes()
    }
}
