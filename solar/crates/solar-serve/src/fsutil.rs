use std::path::Path;

use solar_domain::{SolarError, SolarResult};

#[cfg(unix)]
pub fn private(path: &Path) -> SolarResult<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| SolarError::io("solar.error.serve.state_write", &e))
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
pub fn private(_path: &Path) -> SolarResult<()> {
    Ok(())
}

pub fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> SolarResult<()> {
    let tmp = dir.join(format!("{name}.tmp"));
    let io = |e: std::io::Error| SolarError::io("solar.error.serve.state_write", &e);
    std::fs::write(&tmp, bytes).map_err(io)?;
    private(&tmp)?;
    std::fs::rename(&tmp, dir.join(name)).map_err(io)
}

pub fn read_optional(path: &Path) -> SolarResult<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(raw) => Ok(Some(raw)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(SolarError::io("solar.error.serve.state_read", &e)),
    }
}
