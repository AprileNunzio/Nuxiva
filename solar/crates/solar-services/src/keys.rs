use solar_domain::{Entropy, SolarError, SolarResult};

use crate::spec::ServiceSpec;

const CSRF_PURPOSE: &str = "csrf";
const SESSION_PURPOSE: &str = "session";
const AUDIT_PURPOSE: &str = "audit";
const BACKUP_PURPOSE: &str = "backup";

#[derive(Debug, Clone)]
pub struct ServiceKeys {
    pub csrf: [u8; 32],
    pub session: [u8; 32],
    pub audit: [u8; 32],
    pub backup: [u8; 32],
}

fn derive(spec: ServiceSpec, purpose: &str, master: &[u8; 32]) -> [u8; 32] {
    blake3::derive_key(&format!("{} {purpose}", spec.key_domain), master)
}

impl ServiceKeys {
    #[must_use]
    pub fn derive(spec: ServiceSpec, master: &[u8; 32]) -> Self {
        Self {
            csrf: derive(spec, CSRF_PURPOSE, master),
            session: derive(spec, SESSION_PURPOSE, master),
            audit: derive(spec, AUDIT_PURPOSE, master),
            backup: derive(spec, BACKUP_PURPOSE, master),
        }
    }
}

pub fn fresh_master(entropy: &dyn Entropy) -> SolarResult<[u8; 32]> {
    let mut bytes = [0u8; 32];
    entropy.fill(&mut bytes)?;
    if bytes.iter().all(|b| *b == 0) {
        return Err(SolarError::crypto("solar.error.services.entropy"));
    }
    Ok(bytes)
}

pub fn load_or_create(path: &std::path::Path, entropy: &dyn Entropy) -> SolarResult<[u8; 32]> {
    match std::fs::read(path) {
        Ok(bytes) => <[u8; 32]>::try_from(bytes.as_slice())
            .map_err(|_| SolarError::integrity("solar.error.services.master_corrupt")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let master = fresh_master(entropy)?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| SolarError::io("solar.error.services.master_write", &e))?;
            }
            std::fs::write(path, master)
                .map_err(|e| SolarError::io("solar.error.services.master_write", &e))?;
            Ok(master)
        }
        Err(e) => Err(SolarError::io("solar.error.services.master_read", &e)),
    }
}
