use serde::{Deserialize, Serialize};

use crate::error::{CamError, CamResult};

pub const MAX_FIELD: usize = 128;

#[derive(Clone, Deserialize, Serialize)]
pub struct AccessRequest {
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub networks: Vec<String>,
    #[serde(default)]
    pub own_addrs: Vec<String>,
    #[serde(default)]
    pub allow_basic_plain: bool,
    #[serde(default)]
    pub brand_hint: String,
}

impl std::fmt::Debug for AccessRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccessRequest")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("password", &"***")
            .finish_non_exhaustive()
    }
}

impl AccessRequest {
    pub fn validate(&self) -> CamResult<()> {
        let host_ok = !self.host.is_empty()
            && self.host.len() <= 253
            && self
                .host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'_'));
        let user_ok = self.user.len() <= MAX_FIELD && !self.user.chars().any(char::is_control);
        let pass_ok =
            self.password.len() <= MAX_FIELD && !self.password.chars().any(char::is_control);
        let hint_ok = self.brand_hint.len() <= 32
            && self
                .brand_hint
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if host_ok && user_ok && pass_ok && hint_ok {
            Ok(())
        } else {
            Err(CamError::InvalidInput)
        }
    }
}
