use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use solar_domain::{Entropy, SolarError, SolarResult};
use solar_vault::{Key, KeySource};

pub trait KeyProtector: std::fmt::Debug + Send + Sync {
    fn protect(&self, plain: &[u8]) -> SolarResult<Vec<u8>>;
    fn unprotect(&self, sealed: &[u8]) -> SolarResult<Vec<u8>>;
}

#[cfg(windows)]
#[derive(Debug, Default, Clone, Copy)]
pub struct DpapiProtector;

#[cfg(windows)]
impl KeyProtector for DpapiProtector {
    fn protect(&self, plain: &[u8]) -> SolarResult<Vec<u8>> {
        solar_winsys::protect(plain)
    }

    fn unprotect(&self, sealed: &[u8]) -> SolarResult<Vec<u8>> {
        solar_winsys::unprotect(sealed)
    }
}

#[cfg(not(windows))]
#[derive(Debug, Default, Clone, Copy)]
pub struct DevProtector;

#[cfg(not(windows))]
impl KeyProtector for DevProtector {
    fn protect(&self, plain: &[u8]) -> SolarResult<Vec<u8>> {
        Ok(plain.to_vec())
    }

    fn unprotect(&self, sealed: &[u8]) -> SolarResult<Vec<u8>> {
        Ok(sealed.to_vec())
    }
}

#[derive(Debug)]
pub struct KeyStore {
    path: PathBuf,
    protector: Arc<dyn KeyProtector>,
    entropy: Arc<dyn Entropy>,
}

impl KeyStore {
    #[must_use]
    pub fn new(path: PathBuf, protector: Arc<dyn KeyProtector>, entropy: Arc<dyn Entropy>) -> Self {
        Self {
            path,
            protector,
            entropy,
        }
    }

    fn create(&self) -> SolarResult<[u8; 32]> {
        let mut bytes = [0u8; 32];
        self.entropy.fill(&mut bytes)?;
        let sealed = self.protector.protect(&bytes)?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| SolarError::io("solar.error.keystore.write", &e))?;
        }
        let temp = self.path.with_extension("tmp");
        fs::write(&temp, &sealed).map_err(|e| SolarError::io("solar.error.keystore.write", &e))?;
        fs::rename(&temp, &self.path)
            .map_err(|e| SolarError::io("solar.error.keystore.write", &e))?;
        Ok(bytes)
    }
}

impl KeySource for KeyStore {
    fn key(&self) -> SolarResult<Key> {
        let bytes = match fs::read(&self.path) {
            Ok(sealed) => {
                let plain = self.protector.unprotect(&sealed)?;
                <[u8; 32]>::try_from(plain.as_slice())
                    .map_err(|_| SolarError::integrity("solar.error.keystore.corrupt"))?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.create()?,
            Err(e) => return Err(SolarError::io("solar.error.keystore.read", &e)),
        };
        Ok(Key::from_bytes(bytes))
    }
}
