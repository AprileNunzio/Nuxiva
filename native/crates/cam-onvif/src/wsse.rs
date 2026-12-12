use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha1::{Digest, Sha1};
use zeroize::Zeroizing;

use crate::time::iso;
use crate::xml::escape;

#[must_use]
pub fn digest(nonce: &[u8], created: &str, password: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(nonce);
    hasher.update(created.as_bytes());
    hasher.update(password.as_bytes());
    STANDARD.encode(hasher.finalize())
}

#[must_use]
pub fn header_with(user: &str, password: &str, nonce: &[u8], unix: i64) -> String {
    let created = iso(unix);
    let secret = Zeroizing::new(digest(nonce, &created, password));
    format!(
        "<s:Header><wsse:Security s:mustUnderstand=\"1\" \
xmlns:wsse=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd\" \
xmlns:wsu=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd\">\
<wsse:UsernameToken><wsse:Username>{}</wsse:Username>\
<wsse:Password Type=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest\">{}</wsse:Password>\
<wsse:Nonce EncodingType=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary\">{}</wsse:Nonce>\
<wsu:Created>{created}</wsu:Created></wsse:UsernameToken></wsse:Security></s:Header>",
        escape(user),
        secret.as_str(),
        STANDARD.encode(nonce)
    )
}

#[must_use]
pub fn header(user: &str, password: &str, skew: i64) -> Option<String> {
    let mut nonce = [0_u8; 16];
    getrandom::fill(&mut nonce).ok()?;
    Some(header_with(
        user,
        password,
        &nonce,
        crate::time::now().saturating_add(skew),
    ))
}
