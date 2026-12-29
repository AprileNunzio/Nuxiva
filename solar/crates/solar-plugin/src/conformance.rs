use serde_json::json;
use solar_domain::SolarResult;

use crate::host::PluginHost;

pub fn verify_contract(host: &dyn PluginHost) -> SolarResult<()> {
    let manifest = host.manifest();
    for tool in &manifest.tools {
        host.invoke(&tool.name, &json!({}))
            .map(|_| ())
            .or_else(|error| {
                if error.kind() == solar_domain::ErrorKind::NotFound {
                    Err(error)
                } else {
                    Ok(())
                }
            })?;
    }
    match host.invoke("__undeclared__", &json!({})) {
        Err(error) if error.kind() == solar_domain::ErrorKind::NotFound => Ok(()),
        _ => Err(solar_domain::SolarError::integrity(
            "solar.error.plugin.contract_violation",
        )),
    }
}
