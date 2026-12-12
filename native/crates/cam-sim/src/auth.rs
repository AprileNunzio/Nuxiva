use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use md5::{Digest as _, Md5};
use sha1::Sha1;

pub const REALM: &str = "sim";
pub const NONCE: &str = "dcd98b7102dd2f0e8b11d0f600bfb0c093";

pub fn md5_hex(data: &str) -> String {
    Md5::digest(data.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn field(text: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = text.find(&needle)?.checked_add(needle.len())?;
    let rest = text.get(start..)?;
    Some(rest.get(..rest.find('"')?)?.to_owned())
}

pub fn digest_ok(header: &str, method: &str, user: &str, password: &str) -> bool {
    let (Some(u), Some(uri), Some(response)) = (
        field(header, "username"),
        field(header, "uri"),
        field(header, "response"),
    ) else {
        return false;
    };
    let ha1 = md5_hex(&format!("{user}:{REALM}:{password}"));
    let ha2 = md5_hex(&format!("{method}:{uri}"));
    let expected = match (field(header, "cnonce"), header.contains("nc=")) {
        (Some(cnonce), true) => md5_hex(&format!("{ha1}:{NONCE}:00000001:{cnonce}:auth:{ha2}")),
        _ => md5_hex(&format!("{ha1}:{NONCE}:{ha2}")),
    };
    u == user && response == expected
}

fn tag(body: &str, name: &str) -> Option<String> {
    let open = body
        .find(&format!("<{name}>"))
        .or_else(|| body.find(&format!("<{name} ")))?;
    let rest = body.get(open..)?;
    let start = rest.find('>')?.checked_add(1)?;
    let tail = rest.get(start..)?;
    Some(tail.get(..tail.find('<')?)?.to_owned())
}

pub fn wsse_ok(body: &str, user: &str, password: &str) -> bool {
    let (Some(u), Some(digest), Some(nonce), Some(created)) = (
        tag(body, "wsse:Username"),
        tag(body, "wsse:Password"),
        tag(body, "wsse:Nonce"),
        tag(body, "wsu:Created"),
    ) else {
        return false;
    };
    let Ok(raw) = STANDARD.decode(nonce) else {
        return false;
    };
    let mut hasher = Sha1::new();
    sha1::Digest::update(&mut hasher, &raw);
    sha1::Digest::update(&mut hasher, created.as_bytes());
    sha1::Digest::update(&mut hasher, password.as_bytes());
    let expected = STANDARD.encode(sha1::Digest::finalize(hasher));
    u == user && digest == expected
}

pub fn basic_ok(header: &str, user: &str, password: &str) -> bool {
    header
        .strip_prefix("Basic ")
        .and_then(|b| STANDARD.decode(b.trim()).ok())
        .is_some_and(|raw| raw == format!("{user}:{password}").as_bytes())
}
