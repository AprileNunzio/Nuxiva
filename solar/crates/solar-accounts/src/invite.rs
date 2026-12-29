use serde::{Deserialize, Serialize};
use solar_domain::{Entropy, SolarResult};

pub const INVITE_TTL_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invite {
    pub user_id: String,
    pub hash: String,
    pub expires_ms: u64,
}

pub fn hash_token(token: &str) -> String {
    blake3::hash(token.as_bytes()).to_hex().to_string()
}

pub fn random_hex(entropy: &dyn Entropy, chars: usize) -> SolarResult<String> {
    let mut raw = [0u8; 32];
    entropy.fill(&mut raw)?;
    let mut hex = blake3::Hash::from_bytes(raw).to_hex().to_string();
    hex.truncate(chars);
    Ok(hex)
}
