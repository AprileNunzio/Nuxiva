use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roots {
    pub data: String,
    pub cold: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retention {
    pub continuous_ms: u64,
    pub event_ms: u64,
    pub quota_bytes: u64,
    pub segment_s: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Integration {
    pub nuxiva: bool,
    pub mqtt: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Telegram {
    pub enabled: bool,
    pub token: String,
    pub chat: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Broker {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locks {
    pub keys: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NvrSettings {
    pub v: u32,
    pub language: String,
    pub mode: String,
    pub biometrics: bool,
    pub roots: Roots,
    pub retention: Retention,
    pub integration: Integration,
    #[serde(default)]
    pub telegram: Telegram,
    #[serde(default)]
    pub broker: Broker,
    pub locks: Locks,
}

impl NvrSettings {
    #[must_use]
    pub fn defaults(data_root: &str) -> Self {
        Self {
            v: crate::migrate::CURRENT_VERSION,
            language: "it".to_owned(),
            mode: "balanced".to_owned(),
            biometrics: false,
            roots: Roots {
                data: data_root.to_owned(),
                cold: None,
            },
            retention: Retention {
                continuous_ms: 72 * 3_600_000,
                event_ms: 30 * 24 * 3_600_000,
                quota_bytes: 0,
                segment_s: 60,
            },
            integration: Integration {
                nuxiva: true,
                mqtt: false,
            },
            telegram: Telegram::default(),
            broker: Broker::default(),
            locks: Locks::default(),
        }
    }
}
