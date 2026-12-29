use std::path::Path;

use solar_accounts::Accounts;
use solar_domain::{SolarError, SolarResult};
use solar_webauthn::{Credential, StoredCredential};

use crate::fsutil::{read_optional, write_atomic};

pub const CREDENTIALS: &str = "credentials.json";
pub const ACCOUNTS: &str = "accounts.json";

fn format_error() -> SolarError {
    SolarError::integrity("solar.error.serve.state_format")
}

pub fn ensure_dir(dir: &Path) -> SolarResult<()> {
    std::fs::create_dir_all(dir).map_err(|e| SolarError::io("solar.error.serve.state_dir", &e))
}

pub fn parse_credentials(raw: &[u8]) -> SolarResult<Vec<Credential>> {
    let stored: Vec<StoredCredential> = serde_json::from_slice(raw).map_err(|_| format_error())?;
    stored.iter().map(Credential::from_stored).collect()
}

pub fn parse_accounts(raw: &[u8]) -> SolarResult<Accounts> {
    serde_json::from_slice(raw).map_err(|_| format_error())
}

pub fn load_credentials(dir: &Path) -> SolarResult<Vec<Credential>> {
    read_optional(&dir.join(CREDENTIALS))?
        .map_or_else(|| Ok(Vec::new()), |raw| parse_credentials(&raw))
}

pub fn save_credentials(dir: &Path, credentials: &[Credential]) -> SolarResult<()> {
    let stored: Vec<StoredCredential> = credentials.iter().map(Credential::to_stored).collect();
    let bytes = serde_json::to_vec_pretty(&stored).map_err(|_| format_error())?;
    write_atomic(dir, CREDENTIALS, &bytes)
}

pub fn load_accounts(dir: &Path) -> SolarResult<Accounts> {
    read_optional(&dir.join(ACCOUNTS))?
        .map_or_else(|| Ok(Accounts::new()), |raw| parse_accounts(&raw))
}

pub fn save_accounts(dir: &Path, accounts: &Accounts) -> SolarResult<()> {
    let bytes = serde_json::to_vec_pretty(accounts).map_err(|_| format_error())?;
    write_atomic(dir, ACCOUNTS, &bytes)
}
