use std::collections::BTreeMap;
use std::fmt::Write;

use md5::{Digest, Md5};
use solar_domain::{SolarError, SolarResult};

pub const MAX_RESPONSE: usize = 65_536;
const MAX_HEADERS: usize = 64;

fn bad() -> SolarError {
    SolarError::invalid("solar.error.integrations.rtsp")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    })
}

fn md5_hex(data: &str) -> String {
    hex(&Md5::digest(data.as_bytes()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn parse(bytes: &[u8]) -> SolarResult<Option<(Self, usize)>> {
        let Some(split) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
            if bytes.len() > MAX_RESPONSE {
                return Err(SolarError::limit("solar.error.integrations.rtsp_size"));
            }
            return Ok(None);
        };
        let head = std::str::from_utf8(bytes.get(..split).ok_or_else(bad)?).map_err(|_| bad())?;
        let mut lines = head.split("\r\n");
        let status_line = lines.next().ok_or_else(bad)?;
        let mut parts = status_line.splitn(3, ' ');
        if parts.next() != Some("RTSP/1.0") {
            return Err(bad());
        }
        let status: u16 = parts.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
        let mut headers = BTreeMap::new();
        for line in lines {
            if headers.len() >= MAX_HEADERS {
                return Err(SolarError::limit("solar.error.integrations.rtsp_headers"));
            }
            let (name, value) = line.split_once(':').ok_or_else(bad)?;
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
        let length: usize = headers
            .get("content-length")
            .map_or(Ok(0), |v| v.parse().map_err(|_| bad()))?;
        if length > MAX_RESPONSE {
            return Err(SolarError::limit("solar.error.integrations.rtsp_size"));
        }
        let body_start = split.saturating_add(4);
        let end = body_start.checked_add(length).ok_or_else(bad)?;
        let Some(body) = bytes.get(body_start..end) else {
            return Ok(None);
        };
        Ok(Some((
            Self {
                status,
                headers,
                body: body.to_vec(),
            },
            end,
        )))
    }
}

pub fn request(
    method: &str,
    uri: &str,
    cseq: u32,
    extra: &[(&str, String)],
) -> SolarResult<Vec<u8>> {
    let clean = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic());
    if !clean(method)
        || !clean(uri)
        || extra
            .iter()
            .any(|(k, v)| !clean(k) || v.contains(['\r', '\n']))
    {
        return Err(bad());
    }
    let mut out =
        format!("{method} {uri} RTSP/1.0\r\nCSeq: {cseq}\r\nUser-Agent: Nuxiva-Solar\r\n");
    for (name, value) in extra {
        let _ = write!(out, "{name}: {value}\r\n");
    }
    out.push_str("\r\n");
    Ok(out.into_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub realm: String,
    pub nonce: String,
    pub qop_auth: bool,
}

impl Challenge {
    pub fn parse(header: &str) -> SolarResult<Self> {
        let rest = header
            .trim()
            .strip_prefix("Digest")
            .ok_or_else(|| SolarError::denied("solar.error.integrations.rtsp_auth"))?;
        let mut realm = None;
        let mut nonce = None;
        let mut qop_auth = false;
        for field in rest.split(',') {
            let Some((key, value)) = field.split_once('=') else {
                continue;
            };
            let value = value.trim().trim_matches('"');
            match key.trim().to_ascii_lowercase().as_str() {
                "realm" => realm = Some(value.to_owned()),
                "nonce" => nonce = Some(value.to_owned()),
                "qop" => qop_auth = value.split(',').any(|q| q.trim() == "auth") || value == "auth",
                _ => {}
            }
        }
        match (realm, nonce) {
            (Some(realm), Some(nonce)) if !nonce.is_empty() => Ok(Self {
                realm,
                nonce,
                qop_auth,
            }),
            _ => Err(bad()),
        }
    }

    #[must_use]
    pub fn authorization(
        &self,
        user: &str,
        password: &str,
        method: &str,
        uri: &str,
        cnonce: &str,
    ) -> String {
        let ha1 = md5_hex(&format!("{user}:{}:{password}", self.realm));
        let ha2 = md5_hex(&format!("{method}:{uri}"));
        if self.qop_auth {
            let response = md5_hex(&format!(
                "{ha1}:{}:00000001:{cnonce}:auth:{ha2}",
                self.nonce
            ));
            format!(
                "Digest username=\"{user}\", realm=\"{}\", nonce=\"{}\", uri=\"{uri}\", qop=auth, nc=00000001, cnonce=\"{cnonce}\", response=\"{response}\"",
                self.realm, self.nonce
            )
        } else {
            let response = md5_hex(&format!("{ha1}:{}:{ha2}", self.nonce));
            format!(
                "Digest username=\"{user}\", realm=\"{}\", nonce=\"{}\", uri=\"{uri}\", response=\"{response}\"",
                self.realm, self.nonce
            )
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Media {
    pub kind: String,
    pub codec: String,
    pub control: Option<String>,
}

#[must_use]
pub fn parse_sdp(body: &str) -> Vec<Media> {
    let mut media: Vec<Media> = Vec::new();
    for line in body.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("m=") {
            let kind = rest.split_whitespace().next().unwrap_or("").to_owned();
            media.push(Media {
                kind,
                codec: String::new(),
                control: None,
            });
        } else if let Some(rest) = line.strip_prefix("a=rtpmap:") {
            if let (Some(last), Some((_, enc))) = (media.last_mut(), rest.split_once(' ')) {
                if last.codec.is_empty() {
                    last.codec = enc.split('/').next().unwrap_or("").to_ascii_uppercase();
                }
            }
        } else if let Some(rest) = line.strip_prefix("a=control:") {
            if let Some(last) = media.last_mut() {
                last.control = Some(rest.to_owned());
            }
        }
    }
    media
}

pub fn interleaved_frame(buf: &[u8]) -> SolarResult<Option<(u8, Vec<u8>, usize)>> {
    match buf.first() {
        None => return Ok(None),
        Some(b'$') => {}
        Some(_) => return Err(bad()),
    }
    let (Some(&channel), Some(&high), Some(&low)) = (buf.get(1), buf.get(2), buf.get(3)) else {
        return Ok(None);
    };
    let len = usize::from(u16::from_be_bytes([high, low]));
    let end = 4usize.saturating_add(len);
    Ok(buf
        .get(4..end)
        .map(|payload| (channel, payload.to_vec(), end)))
}
