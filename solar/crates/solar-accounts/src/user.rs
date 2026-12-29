use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

pub const MAX_NAME_CHARS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Admin,
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub identity: String,
    pub created_ms: u64,
    #[serde(default)]
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserView {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub identity: String,
    pub permissions: Vec<String>,
    pub devices: usize,
    pub invite_pending: bool,
}

pub fn clean_name(raw: &str) -> SolarResult<String> {
    let name = raw.trim();
    let valid = !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '\''));
    if valid {
        Ok(name.to_owned())
    } else {
        Err(SolarError::invalid("solar.error.accounts.name"))
    }
}

pub const PERMISSIONS: [&str; 6] = [
    "users.manage",
    "apps.control",
    "audit.read",
    "backup.run",
    "metrics.read",
    "tls.rotate",
];

const APP_PREFIX: &str = "apps.control:";

#[must_use]
pub fn permission_known(permission: &str) -> bool {
    if PERMISSIONS.contains(&permission) {
        return true;
    }
    permission.strip_prefix(APP_PREFIX).is_some_and(|app| {
        !app.is_empty()
            && app.len() <= 48
            && app
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
    })
}

#[must_use]
pub fn app_permission(app: &str) -> String {
    format!("{APP_PREFIX}{app}")
}
