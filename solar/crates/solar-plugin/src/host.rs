use serde_json::Value;
use solar_contract::PluginManifest;
use solar_domain::SolarResult;

pub const MAX_INPUT_BYTES: usize = 256 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

pub trait PluginHost: core::fmt::Debug + Send + Sync {
    fn manifest(&self) -> &PluginManifest;
    fn invoke(&self, tool: &str, input: &Value) -> SolarResult<Value>;
}
