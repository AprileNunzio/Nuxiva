use serde_json::Value;
use solar_contract::PluginManifest;
use solar_domain::{SolarError, SolarResult};

use crate::host::PluginHost;

pub const ECHO_MANIFEST: &str = r#"{"id":"echo-demo","name_key":"plugin.echo.name","version":"1.0.0","contract":{"major":1,"minor":0},"kind":"tool","isolation":"wasm","digest":"0000000000000000000000000000000000000000000000000000000000000000","capabilities":["read_project"],"tools":[{"name":"echo","description_key":"plugin.echo.tool","requires":"read_project"}]}"#;

#[derive(Debug)]
pub struct EchoPlugin {
    manifest: PluginManifest,
}

impl EchoPlugin {
    pub fn new() -> SolarResult<Self> {
        Ok(Self {
            manifest: PluginManifest::parse(ECHO_MANIFEST.as_bytes())?,
        })
    }
}

impl PluginHost for EchoPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn invoke(&self, tool: &str, input: &Value) -> SolarResult<Value> {
        if tool == "echo" {
            Ok(input.clone())
        } else {
            Err(SolarError::not_found("solar.error.plugin.unknown_tool"))
        }
    }
}
