use crate::error::{SettingsError, SettingsResult};
use crate::model::NvrSettings;

const LANGUAGES: [&str; 4] = ["it", "en", "fr", "es"];
const MODES: [&str; 3] = ["balanced", "saver", "accuracy"];
const LOCKABLE: [&str; 5] = ["mode", "language", "retention", "roots", "biometrics"];

fn safe_path(path: &str) -> bool {
    path.starts_with('/') && !path.contains("..") && !path.contains('\0') && path.len() <= 1024
}

fn token_ok(token: &str) -> bool {
    let Some((id, secret)) = token.split_once(':') else {
        return false;
    };
    (6..=12).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && (30..=60).contains(&secret.len())
        && secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn chat_ok(chat: &str) -> bool {
    let digits = chat.strip_prefix('-').unwrap_or(chat);
    (1..=20).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
}

fn host_ok(host: &str) -> bool {
    (1..=253).contains(&host.len())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.starts_with(['.', '-'])
}

fn plain_ok(value: &str) -> bool {
    value.len() <= 128 && !value.chars().any(char::is_control)
}

impl NvrSettings {
    fn broker_ok(&self) -> bool {
        let b = &self.broker;
        if b.host.is_empty() {
            return !self.integration.mqtt && b.user.is_empty() && b.pass.is_empty() && b.port == 0;
        }
        host_ok(&b.host)
            && b.port != 0
            && plain_ok(&b.user)
            && plain_ok(&b.pass)
            && (b.pass.is_empty() || !b.user.is_empty())
    }

    fn telegram_ok(&self) -> bool {
        let t = &self.telegram;
        let empty = t.token.is_empty() && t.chat.is_empty();
        if !t.enabled {
            return empty || (token_ok(&t.token) && chat_ok(&t.chat));
        }
        token_ok(&t.token) && chat_ok(&t.chat)
    }

    pub fn validate(&self) -> SettingsResult<()> {
        let paths_ok =
            safe_path(&self.roots.data) && self.roots.cold.as_deref().is_none_or(safe_path);
        let retention_ok = (10..=600).contains(&self.retention.segment_s)
            && self.retention.continuous_ms > 0
            && self.retention.event_ms >= self.retention.continuous_ms;
        let locks_ok = self
            .locks
            .keys
            .iter()
            .all(|k| LOCKABLE.contains(&k.as_str()));
        if LANGUAGES.contains(&self.language.as_str())
            && MODES.contains(&self.mode.as_str())
            && paths_ok
            && retention_ok
            && locks_ok
            && self.telegram_ok()
            && self.broker_ok()
        {
            Ok(())
        } else {
            Err(SettingsError::Invalid)
        }
    }
}
