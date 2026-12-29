use serde::{Deserialize, Serialize};
use solar_domain::SolarResult;

use crate::b64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential {
    pub user: String,
    pub id: Vec<u8>,
    pub public_key: Vec<u8>,
    pub sign_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCredential {
    pub user: String,
    pub id: String,
    pub public_key: String,
    pub sign_count: u32,
}

impl Credential {
    #[must_use]
    pub fn to_stored(&self) -> StoredCredential {
        StoredCredential {
            user: self.user.clone(),
            id: b64::encode(&self.id),
            public_key: b64::encode(&self.public_key),
            sign_count: self.sign_count,
        }
    }

    pub fn from_stored(stored: &StoredCredential) -> SolarResult<Self> {
        Ok(Self {
            user: stored.user.clone(),
            id: b64::decode(&stored.id)?,
            public_key: b64::decode(&stored.public_key)?,
            sign_count: stored.sign_count,
        })
    }
}
