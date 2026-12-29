use std::fs;
use std::path::PathBuf;

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use serde::{Deserialize, Serialize};
use solar_domain::{Entropy, SolarError, SolarResult};

const MIN_PASSWORD: usize = 12;
const MAX_PASSWORD: usize = 256;
const MAX_USER: usize = 64;
const FILE: &str = "accounts.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Account {
    user: String,
    hash: String,
}

#[derive(Debug)]
pub struct AccountStore {
    path: PathBuf,
    accounts: Vec<Account>,
    decoy: String,
}

fn valid_user(user: &str) -> bool {
    !user.is_empty()
        && user.len() <= MAX_USER
        && user
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn salt(entropy: &dyn Entropy) -> SolarResult<SaltString> {
    let mut raw = [0u8; 16];
    entropy.fill(&mut raw)?;
    SaltString::encode_b64(&raw).map_err(|_| SolarError::crypto("solar.error.services.salt"))
}

fn hash(password: &str, entropy: &dyn Entropy) -> SolarResult<String> {
    Argon2::default()
        .hash_password(password.as_bytes(), &salt(entropy)?)
        .map(|h| h.to_string())
        .map_err(|_| SolarError::crypto("solar.error.services.hash"))
}

impl AccountStore {
    pub fn open(dir: &std::path::Path, entropy: &dyn Entropy) -> SolarResult<Self> {
        let path = dir.join(FILE);
        let accounts = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| SolarError::integrity("solar.error.services.accounts"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(SolarError::io("solar.error.services.accounts_read", &e)),
        };
        Ok(Self {
            path,
            accounts,
            decoy: hash("decoy-password-never-valid", entropy)?,
        })
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    pub fn set_password(
        &mut self,
        user: &str,
        password: &str,
        entropy: &dyn Entropy,
    ) -> SolarResult<()> {
        if !valid_user(user) {
            return Err(SolarError::invalid("solar.error.services.user"));
        }
        if password.len() < MIN_PASSWORD || password.len() > MAX_PASSWORD {
            return Err(SolarError::invalid("solar.error.services.password"));
        }
        let entry = Account {
            user: user.to_owned(),
            hash: hash(password, entropy)?,
        };
        match self.accounts.iter_mut().find(|a| a.user == user) {
            Some(existing) => *existing = entry,
            None => self.accounts.push(entry),
        }
        self.save()
    }

    fn save(&self) -> SolarResult<()> {
        let bytes = serde_json::to_vec(&self.accounts)
            .map_err(|_| SolarError::invalid("solar.error.services.accounts"))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| SolarError::io("solar.error.services.accounts_write", &e))?;
        }
        let temp = self.path.with_extension("tmp");
        fs::write(&temp, bytes)
            .and_then(|()| fs::rename(&temp, &self.path))
            .map_err(|e| SolarError::io("solar.error.services.accounts_write", &e))
    }

    pub fn verify(&self, user: &str, password: &str) -> SolarResult<()> {
        let account = self.accounts.iter().find(|a| a.user == user);
        let stored = account.map_or(self.decoy.as_str(), |a| a.hash.as_str());
        let parsed = PasswordHash::new(stored)
            .map_err(|_| SolarError::integrity("solar.error.services.accounts"))?;
        let matches = Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
        if matches && account.is_some() {
            Ok(())
        } else {
            Err(SolarError::denied("solar.error.services.credentials"))
        }
    }
}
