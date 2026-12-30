use serde::{Deserialize, Serialize};

use crate::error::{LinuxError, LinuxResult};

const ALLOWED_CAPABILITIES: &[&str] = &["CAP_NET_BIND_SERVICE", "CAP_SYS_NICE"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeConfig {
    pub hub: String,
    pub user: String,
    pub binary: String,
    pub state_dir: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub audio: bool,
}

fn safe_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("..")
        && !path.contains("//")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
}

fn safe_user(user: &str) -> bool {
    let mut chars = user.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && user.len() <= 32
        && user != "root"
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

fn safe_hub(hub: &str) -> bool {
    hub.strip_prefix("https://").is_some_and(|rest| {
        !rest.is_empty()
            && rest.len() <= 253
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    })
}

impl NodeConfig {
    pub fn validate(&self) -> LinuxResult<()> {
        if !safe_hub(&self.hub) {
            return Err(LinuxError::Hub);
        }
        if !safe_user(&self.user) {
            return Err(LinuxError::User);
        }
        if !safe_path(&self.binary) || !safe_path(&self.state_dir) {
            return Err(LinuxError::Path);
        }
        if self
            .capabilities
            .iter()
            .any(|cap| !ALLOWED_CAPABILITIES.contains(&cap.as_str()))
        {
            return Err(LinuxError::Capability);
        }
        Ok(())
    }
}
