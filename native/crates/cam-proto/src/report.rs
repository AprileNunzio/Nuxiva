use serde::{Deserialize, Serialize};

use crate::capability::Capabilities;
use crate::stream::StreamProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Onvif,
    RtspProbe,
    Manual,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub vendor: String,
    pub model: String,
    pub firmware: String,
    pub serial: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    pub code: String,
}

impl Warning {
    #[must_use]
    pub fn new(code: &str) -> Self {
        Self {
            code: code.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovery {
    pub host: String,
    pub method: Method,
    pub device: DeviceInfo,
    pub brand: String,
    pub streams: Vec<StreamProfile>,
    pub capabilities: Capabilities,
    pub clock_skew_s: i64,
    pub warnings: Vec<Warning>,
    #[serde(default)]
    pub advice: Vec<crate::advice::Advice>,
}
