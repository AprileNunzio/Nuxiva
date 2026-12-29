use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use solar_domain::{Entropy, SolarError, SolarResult};
use solar_vault::{Key, Vault};

use crate::audit::{Chain, hex, verify_text};
use crate::handoff::unhex;

pub const FILES: [&str; 3] = ["accounts.json", "links.json", "audit.log"];
const DIR: &str = "backups";
const EXT: &str = "nsb";
const AAD: &[u8] = b"nuxiva-solar-backup-v1";
const KEEP: usize = 10;
const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    v: u8,
    created: u64,
    files: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Proof {
    pub name: String,
    pub files: usize,
    pub chain: Chain,
}

#[derive(Debug)]
pub struct Backups {
    data: PathBuf,
    vault: Vault,
    audit_key: [u8; 32],
}

#[must_use]
pub fn valid_name(name: &str) -> bool {
    name.len() <= 24
        && name.len() >= 2
        && name.starts_with('b')
        && name
            .bytes()
            .skip(1)
            .all(|b| b.is_ascii_digit() || b == b'-')
}

impl Backups {
    pub fn new(
        data: PathBuf,
        key: [u8; 32],
        audit_key: [u8; 32],
        entropy: Arc<dyn Entropy>,
    ) -> SolarResult<Self> {
        Ok(Self {
            data,
            vault: Vault::new(&Key::from_bytes(key), entropy)?,
            audit_key,
        })
    }

    fn dir(&self) -> PathBuf {
        self.data.join(DIR)
    }

    fn file(&self, name: &str) -> SolarResult<PathBuf> {
        if !valid_name(name) {
            return Err(SolarError::invalid("solar.error.services.backup_name"));
        }
        Ok(self.dir().join(format!("{name}.{EXT}")))
    }

    pub fn list(&self) -> SolarResult<Vec<String>> {
        let mut names = Vec::new();
        match fs::read_dir(self.dir()) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let stem = path.file_stem().and_then(|s| s.to_str());
                    let ext = path.extension().and_then(|s| s.to_str());
                    if let (Some(stem), Some(EXT)) = (stem, ext) {
                        if valid_name(stem) {
                            names.push(stem.to_owned());
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(SolarError::io("solar.error.services.backup_read", &e)),
        }
        names.sort();
        Ok(names)
    }

    pub fn create(&self, now_ms: u64) -> SolarResult<String> {
        let mut files = BTreeMap::new();
        for name in FILES {
            match fs::read(self.data.join(name)) {
                Ok(bytes) => {
                    files.insert(name.to_owned(), hex(&bytes));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(SolarError::io("solar.error.services.backup_read", &e)),
            }
        }
        let plain = serde_json::to_vec(&Payload {
            v: 1,
            created: now_ms,
            files,
        })
        .map_err(|_| SolarError::invalid("solar.error.services.backup"))?;
        let sealed = self.vault.seal(AAD, &plain)?;
        let existing = self.list()?;
        let prefix = format!("b{now_ms:013}");
        let n = existing.iter().filter(|e| e.starts_with(&prefix)).count();
        let name = format!("{prefix}-{n:02}");
        fs::create_dir_all(self.dir())
            .map_err(|e| SolarError::io("solar.error.services.backup_write", &e))?;
        let path = self.file(&name)?;
        let temp = path.with_extension("tmp");
        fs::write(&temp, sealed)
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(|e| SolarError::io("solar.error.services.backup_write", &e))?;
        let all = self.list()?;
        for old in all.iter().take(all.len().saturating_sub(KEEP)) {
            let _ = fs::remove_file(self.file(old)?);
        }
        Ok(name)
    }

    fn open(&self, name: &str) -> SolarResult<BTreeMap<String, Vec<u8>>> {
        let path = self.file(name)?;
        let meta = fs::metadata(&path)
            .map_err(|_| SolarError::not_found("solar.error.services.backup_missing"))?;
        if meta.len() > MAX_BYTES {
            return Err(SolarError::limit("solar.error.services.backup"));
        }
        let sealed =
            fs::read(&path).map_err(|e| SolarError::io("solar.error.services.backup_read", &e))?;
        let plain = self.vault.open(AAD, &sealed)?;
        let payload: Payload = serde_json::from_slice(&plain)
            .map_err(|_| SolarError::integrity("solar.error.services.backup"))?;
        if payload.v != 1 {
            return Err(SolarError::integrity("solar.error.services.backup"));
        }
        let mut out = BTreeMap::new();
        for (file, text) in payload.files {
            if !FILES.contains(&file.as_str()) {
                return Err(SolarError::integrity("solar.error.services.backup"));
            }
            let bytes = unhex(&text).ok_or(SolarError::integrity("solar.error.services.backup"))?;
            out.insert(file, bytes);
        }
        Ok(out)
    }

    pub fn check(&self, name: &str) -> SolarResult<Proof> {
        let files = self.open(name)?;
        let log = files
            .get("audit.log")
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned());
        let chain = verify_text(&self.audit_key, &log);
        if !chain.valid {
            return Err(SolarError::integrity("solar.error.services.backup_chain"));
        }
        for file in ["accounts.json", "links.json"] {
            if let Some(bytes) = files.get(file) {
                serde_json::from_slice::<serde_json::Value>(bytes)
                    .map_err(|_| SolarError::integrity("solar.error.services.backup"))?;
            }
        }
        Ok(Proof {
            name: name.to_owned(),
            files: files.len(),
            chain,
        })
    }

    pub fn apply(&self, name: &str, now_ms: u64) -> SolarResult<String> {
        self.check(name)?;
        let safety = self.create(now_ms)?;
        let files = self.open(name)?;
        for file in FILES.into_iter().filter(|f| *f != "audit.log") {
            let target = self.data.join(file);
            match files.get(file) {
                Some(bytes) => {
                    let temp = target.with_extension("restore");
                    fs::write(&temp, bytes)
                        .and_then(|()| fs::rename(&temp, &target))
                        .map_err(|e| SolarError::io("solar.error.services.backup_write", &e))?;
                }
                None => match fs::remove_file(&target) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(SolarError::io("solar.error.services.backup_write", &e)),
                },
            }
        }
        Ok(safety)
    }
}
