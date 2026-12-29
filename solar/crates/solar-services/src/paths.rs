use std::path::PathBuf;

use solar_domain::{SolarError, SolarResult};

use crate::spec::ServiceSpec;

pub fn data_dir(spec: ServiceSpec) -> SolarResult<PathBuf> {
    let base = if let Some(custom) = std::env::var_os("NUXIVA_SERVICES_DIR") {
        PathBuf::from(custom)
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map_or_else(PathBuf::new, |p| {
            PathBuf::from(p).join("Nuxiva").join("Services")
        })
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map_or_else(PathBuf::new, |p| p.join("nuxiva").join("services"))
    };
    if !base.is_absolute() {
        return Err(SolarError::invalid("solar.error.services.data_dir"));
    }
    Ok(base.join(spec.data_dir))
}
