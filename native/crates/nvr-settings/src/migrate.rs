use crate::error::{SettingsError, SettingsResult};
use crate::model::NvrSettings;

pub const CURRENT_VERSION: u32 = 1;
pub const MAX_BYTES: usize = 65_536;

pub fn load(bytes: &[u8]) -> SettingsResult<NvrSettings> {
    if bytes.len() > MAX_BYTES {
        return Err(SettingsError::TooLarge);
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| SettingsError::Invalid)?;
    let version = value
        .get("v")
        .and_then(serde_json::Value::as_u64)
        .ok_or(SettingsError::Invalid)?;
    if version != u64::from(CURRENT_VERSION) {
        return Err(SettingsError::Version);
    }
    let settings: NvrSettings =
        serde_json::from_value(value).map_err(|_| SettingsError::Invalid)?;
    settings.validate()?;
    Ok(settings)
}
