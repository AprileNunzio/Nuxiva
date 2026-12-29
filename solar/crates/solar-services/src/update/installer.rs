use std::fs;
use std::io::Write;
use std::path::Path;

use solar_domain::{SolarError, SolarResult};

use super::package::PRODUCT;

fn io(e: &std::io::Error) -> SolarError {
    SolarError::io("solar.error.services.update_install", e)
}

pub fn install(dir: &Path, payload: &[u8]) -> SolarResult<()> {
    let current = dir.join(PRODUCT);
    let next = dir.join(format!("{PRODUCT}.next"));
    let prev = dir.join(format!("{PRODUCT}.prev"));
    let mut file = fs::File::create(&next).map_err(|e| io(&e))?;
    file.write_all(payload).map_err(|e| io(&e))?;
    file.sync_all().map_err(|e| io(&e))?;
    drop(file);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&next, fs::Permissions::from_mode(0o755)).map_err(|e| io(&e))?;
    }
    if current.exists() {
        fs::copy(&current, &prev).map_err(|e| io(&e))?;
    }
    fs::rename(&next, &current).map_err(|e| io(&e))
}

pub fn rollback(dir: &Path) -> SolarResult<()> {
    let current = dir.join(PRODUCT);
    let prev = dir.join(format!("{PRODUCT}.prev"));
    if !prev.exists() {
        return Err(SolarError::not_found(
            "solar.error.services.update_no_previous",
        ));
    }
    let staged = dir.join(format!("{PRODUCT}.rollback"));
    fs::copy(&prev, &staged).map_err(|e| io(&e))?;
    fs::rename(&staged, &current).map_err(|e| io(&e))
}
