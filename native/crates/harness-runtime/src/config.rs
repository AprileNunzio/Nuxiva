use std::net::IpAddr;
use std::path::PathBuf;

use harness_core::{HarnessError, HarnessResult};
use harness_night::Window;

pub const DEFAULT_OLLAMA: &str = "http://127.0.0.1:11434";
pub const DEFAULT_SOCKET: &str = "/run/nuxiva/sandbox/broker.sock";
pub const DEFAULT_ENV_FILE: &str = "/etc/nuxiva/nuxiva.env";
pub const DEFAULT_DATA: &str = "/var/lib/nuxiva/harness_tuning";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub ollama: String,
    pub model: String,
    pub socket: PathBuf,
    pub env_file: PathBuf,
    pub data_dir: PathBuf,
    pub knowledge_dir: PathBuf,
    pub scorer: PathBuf,
    pub window: Window,
    pub utc_offset_minutes: i16,
    pub k: u8,
    pub max_tasks: usize,
    pub night_executions: u32,
    pub min_strength: u8,
}

fn fail(message: &str) -> HarnessError {
    HarnessError::Executor(message.to_owned())
}

#[must_use]
pub fn loopback(url: &str) -> bool {
    let rest = url.strip_prefix("http://").unwrap_or("");
    let authority = rest.split('/').next().unwrap_or("");
    if authority.contains('@') || authority.is_empty() {
        return false;
    }
    let host = if let Some(inner) = authority.strip_prefix('[') {
        inner.split(']').next().unwrap_or("")
    } else {
        authority.rsplit_once(':').map_or(authority, |(h, _)| h)
    };
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub fn parse_window(text: &str) -> HarnessResult<Window> {
    let (start, end) = text
        .split_once('-')
        .ok_or_else(|| fail("window must be HH:MM-HH:MM"))?;
    let minutes = |part: &str| -> HarnessResult<u16> {
        let (h, m) = part
            .trim()
            .split_once(':')
            .ok_or_else(|| fail("invalid window time"))?;
        let hours: u16 = h.parse().map_err(|_| fail("invalid window hour"))?;
        let mins: u16 = m.parse().map_err(|_| fail("invalid window minute"))?;
        if hours > 23 || mins > 59 {
            return Err(fail("window time out of range"));
        }
        Ok(hours.saturating_mul(60).saturating_add(mins))
    };
    Window::new(minutes(start)?, minutes(end)?)
}

fn number<T: std::str::FromStr>(raw: Option<String>, default: T, what: &str) -> HarnessResult<T> {
    match raw {
        None => Ok(default),
        Some(text) => text.trim().parse().map_err(|_| fail(what)),
    }
}

impl Config {
    pub fn from_lookup(get: &dyn Fn(&str) -> Option<String>) -> HarnessResult<Self> {
        let ollama = get("NUXIVA_HARNESS_OLLAMA").unwrap_or_else(|| DEFAULT_OLLAMA.to_owned());
        if !loopback(&ollama) {
            return Err(fail("the model endpoint must be a loopback http address"));
        }
        let model = get("NUXIVA_HARNESS_MODEL").unwrap_or_default();
        if model.trim().is_empty() || model.len() > 128 || model.chars().any(char::is_control) {
            return Err(fail("NUXIVA_HARNESS_MODEL is required"));
        }
        let data_dir =
            PathBuf::from(get("NUXIVA_HARNESS_DATA").unwrap_or_else(|| DEFAULT_DATA.to_owned()));
        let knowledge_dir = get("NUXIVA_HARNESS_KNOWLEDGE")
            .map_or_else(|| data_dir.join("knowledge"), PathBuf::from);
        let scorer =
            get("NUXIVA_HARNESS_SCORER").map_or_else(|| data_dir.join("scorer.py"), PathBuf::from);
        let config = Self {
            ollama,
            model,
            socket: PathBuf::from(
                get("NUXIVA_SANDBOX_SOCKET").unwrap_or_else(|| DEFAULT_SOCKET.to_owned()),
            ),
            env_file: PathBuf::from(
                get("NUXIVA_ENV_FILE").unwrap_or_else(|| DEFAULT_ENV_FILE.to_owned()),
            ),
            data_dir,
            knowledge_dir,
            scorer,
            window: parse_window(
                &get("NUXIVA_HARNESS_WINDOW").unwrap_or_else(|| "02:00-05:00".to_owned()),
            )?,
            utc_offset_minutes: number(
                get("NUXIVA_HARNESS_UTC_OFFSET"),
                0i16,
                "invalid UTC offset",
            )?,
            k: number(get("NUXIVA_HARNESS_K"), 2u8, "invalid K")?,
            max_tasks: number(
                get("NUXIVA_HARNESS_MAX_TASKS"),
                8usize,
                "invalid task limit",
            )?,
            night_executions: number(
                get("NUXIVA_HARNESS_EXECUTIONS"),
                256u32,
                "invalid execution budget",
            )?,
            min_strength: number(
                get("NUXIVA_HARNESS_MIN_STRENGTH"),
                2u8,
                "invalid isolation strength",
            )?,
        };
        if !config.socket.is_absolute()
            || !config.data_dir.is_absolute()
            || !config.knowledge_dir.is_absolute()
            || !config.scorer.is_absolute()
            || !config.env_file.is_absolute()
            || !(-840..=840).contains(&config.utc_offset_minutes)
        {
            return Err(fail("paths must be absolute and the offset within +-14h"));
        }
        Ok(config)
    }

    #[must_use]
    pub fn inbox(&self) -> PathBuf {
        self.data_dir.join("inbox")
    }
}
