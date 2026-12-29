use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use solar_audit::hex;
use solar_domain::{Entropy, SolarError, SolarResult};
use solar_vault::{Key, Vault};

use crate::fsutil::{read_optional, write_atomic};

const AAD: &[u8] = b"nuxiva.solar.backup.v1";
const DIR: &str = "backups";
pub const FILES: [&str; 3] = ["accounts.json", "credentials.json", "apps.json"];

#[derive(Debug, Serialize, Deserialize)]
pub struct Payload {
    pub version: u8,
    pub created_ms: u64,
    pub files: BTreeMap<String, String>,
}

#[derive(Debug)]
pub struct Created {
    pub name: String,
    pub recovery_key: String,
    pub blob: String,
}

fn name_ok(name: &str) -> bool {
    name.strip_suffix(".nxb").is_some_and(|stem| {
        !stem.is_empty() && stem.len() <= 20 && stem.bytes().all(|b| b.is_ascii_digit())
    })
}

pub fn create(dir: &Path, entropy: &Arc<dyn Entropy>, now_ms: u64) -> SolarResult<Created> {
    let mut files = BTreeMap::new();
    for name in FILES {
        if let Some(raw) = read_optional(&dir.join(name))? {
            files.insert(
                name.to_owned(),
                String::from_utf8(raw)
                    .map_err(|_| SolarError::integrity("solar.error.backup.format"))?,
            );
        }
    }
    let payload = serde_json::to_vec(&Payload {
        version: 1,
        created_ms: now_ms,
        files,
    })
    .map_err(|_| SolarError::invalid("solar.error.backup.format"))?;
    let mut raw = [0u8; 32];
    entropy.fill(&mut raw)?;
    let recovery = Key::from_bytes(raw);
    let vault = Vault::new(&recovery, Arc::clone(entropy))?;
    let sealed = vault.seal(AAD, &payload)?;
    let name = format!("{now_ms}.nxb");
    let backups = dir.join(DIR);
    std::fs::create_dir_all(&backups)
        .map_err(|e| SolarError::io("solar.error.backup.write", &e))?;
    write_atomic(&backups, &name, &sealed)?;
    Ok(Created {
        name,
        recovery_key: hex::encode(&raw),
        blob: hex::encode(&sealed),
    })
}

pub fn list(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.join(DIR)).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| name_ok(n))
                .collect()
        },
    );
    names.sort();
    names
}

pub fn read(dir: &Path, name: &str) -> SolarResult<Vec<u8>> {
    if !name_ok(name) {
        return Err(SolarError::invalid("solar.error.backup.name"));
    }
    read_optional(&dir.join(DIR).join(name))?
        .ok_or_else(|| SolarError::not_found("solar.error.backup.missing"))
}

pub fn open(blob: &[u8], recovery_key: &str, entropy: &Arc<dyn Entropy>) -> SolarResult<Payload> {
    let bytes = hex::decode(recovery_key.trim())
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| SolarError::invalid("solar.error.backup.key"))?;
    let vault = Vault::new(&Key::from_bytes(bytes), Arc::clone(entropy))?;
    let plain = vault
        .open(AAD, blob)
        .map_err(|_| SolarError::denied("solar.error.backup.key"))?;
    let payload: Payload = serde_json::from_slice(&plain)
        .map_err(|_| SolarError::integrity("solar.error.backup.format"))?;
    if payload.version != 1 {
        return Err(SolarError::integrity("solar.error.backup.format"));
    }
    Ok(payload)
}
