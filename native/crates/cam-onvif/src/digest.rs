use md5::Md5;
use sha2::{Digest, Sha256};

use crate::xml::escape;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub realm: String,
    pub nonce: String,
    pub opaque: String,
    pub qop_auth: bool,
    pub sha256: bool,
}

fn param(text: &str, name: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(offset) = lower.get(from..).and_then(|s| s.find(name)) {
        let at = from.saturating_add(offset);
        let after = at.saturating_add(name.len());
        let boundary = at == 0 || lower.get(..at).is_some_and(|h| h.ends_with([' ', ',']));
        if boundary && lower.get(after..).is_some_and(|t| t.starts_with('=')) {
            let value = text.get(after.saturating_add(1)..)?;
            return Some(match value.strip_prefix('"') {
                Some(quoted) => quoted.split('"').next()?.to_owned(),
                None => value.split(',').next()?.trim().to_owned(),
            });
        }
        from = after;
    }
    None
}

#[must_use]
pub fn parse(header: &str) -> Option<Challenge> {
    let body = header.trim().strip_prefix_ci("Digest")?;
    let algorithm = param(body, "algorithm")
        .unwrap_or_else(|| "MD5".to_owned())
        .to_ascii_uppercase();
    let sha256 = match algorithm.as_str() {
        "MD5" => false,
        "SHA-256" => true,
        _ => return None,
    };
    let qop = param(body, "qop").unwrap_or_default();
    Some(Challenge {
        realm: param(body, "realm")?,
        nonce: param(body, "nonce")?,
        opaque: param(body, "opaque").unwrap_or_default(),
        qop_auth: qop.split(',').any(|q| q.trim() == "auth"),
        sha256,
    })
}

trait StripCi {
    fn strip_prefix_ci(&self, prefix: &str) -> Option<&str>;
}

impl StripCi for str {
    fn strip_prefix_ci(&self, prefix: &str) -> Option<&str> {
        let head = self.get(..prefix.len())?;
        if head.eq_ignore_ascii_case(prefix) {
            self.get(prefix.len()..)
        } else {
            None
        }
    }
}

fn hash(sha256: bool, data: &str) -> String {
    let bytes: Vec<u8> = if sha256 {
        Sha256::digest(data.as_bytes()).to_vec()
    } else {
        Md5::digest(data.as_bytes()).to_vec()
    };
    hex(&bytes)
}

#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(
        String::with_capacity(bytes.len().saturating_mul(2)),
        |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        },
    )
}

#[must_use]
pub fn authorization(
    c: &Challenge,
    user: &str,
    password: &str,
    method: &str,
    uri: &str,
    cnonce: &str,
) -> String {
    let ha1 = hash(c.sha256, &format!("{user}:{}:{password}", c.realm));
    let ha2 = hash(c.sha256, &format!("{method}:{uri}"));
    let nc = "00000001";
    let (response, qop) = if c.qop_auth {
        (
            hash(
                c.sha256,
                &format!("{ha1}:{}:{nc}:{cnonce}:auth:{ha2}", c.nonce),
            ),
            format!(", qop=auth, nc={nc}, cnonce=\"{cnonce}\""),
        )
    } else {
        (
            hash(c.sha256, &format!("{ha1}:{}:{ha2}", c.nonce)),
            String::new(),
        )
    };
    let opaque = if c.opaque.is_empty() {
        String::new()
    } else {
        format!(", opaque=\"{}\"", escape(&c.opaque))
    };
    let algorithm = if c.sha256 { ", algorithm=SHA-256" } else { "" };
    format!(
        "Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{uri}\", response=\"{response}\"{qop}{opaque}{algorithm}",
        escape(user),
        escape(&c.realm),
        escape(&c.nonce)
    )
}

#[must_use]
pub fn cnonce() -> String {
    let mut raw = [0_u8; 8];
    if getrandom::fill(&mut raw).is_err() {
        return "0000000000000000".to_owned();
    }
    hex(&raw)
}
