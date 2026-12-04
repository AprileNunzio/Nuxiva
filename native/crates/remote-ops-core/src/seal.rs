use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{RemoteError, RemoteResult};

pub const NONCE_LEN: usize = 24;
pub const KEY_LEN: usize = 32;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sealed {
    pub nonce: Vec<u8>,
    pub data: Vec<u8>,
}

impl std::fmt::Debug for Sealed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sealed(..)")
    }
}

pub struct Sealer {
    key: Zeroizing<[u8; KEY_LEN]>,
}

impl std::fmt::Debug for Sealer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sealer(..)")
    }
}

impl Sealer {
    pub fn random() -> RemoteResult<Self> {
        let mut key = Zeroizing::new([0_u8; KEY_LEN]);
        getrandom::fill(key.as_mut()).map_err(|_| RemoteError::Seal)?;
        Ok(Self { key })
    }

    pub fn from_bytes(bytes: &[u8]) -> RemoteResult<Self> {
        let key: [u8; KEY_LEN] = bytes
            .try_into()
            .map_err(|_| RemoteError::Invalid("remote.invalid.key"))?;
        Ok(Self {
            key: Zeroizing::new(key),
        })
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(self.key.as_ref().into())
    }

    pub fn seal(&self, plain: &[u8], aad: &[u8]) -> RemoteResult<Sealed> {
        let mut nonce = [0_u8; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|_| RemoteError::Seal)?;
        let data = self
            .cipher()
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad })
            .map_err(|_| RemoteError::Seal)?;
        Ok(Sealed {
            nonce: nonce.to_vec(),
            data,
        })
    }

    pub fn open(&self, sealed: &Sealed, aad: &[u8]) -> RemoteResult<Zeroizing<Vec<u8>>> {
        if sealed.nonce.len() != NONCE_LEN {
            return Err(RemoteError::Tampered);
        }
        self.cipher()
            .decrypt(
                XNonce::from_slice(&sealed.nonce),
                Payload {
                    msg: sealed.data.as_slice(),
                    aad,
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| RemoteError::Tampered)
    }
}
