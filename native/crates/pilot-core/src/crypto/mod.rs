use aes::Aes256;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cbc::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use crate::error::{PilotError, PilotResult};

type Aes256CbcEnc = cbc::Encryptor<Aes256>;
type Aes256CbcDec = cbc::Decryptor<Aes256>;
type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct SealedKey {
    enc_key: Zeroizing<[u8; 32]>,
    mac_key: Zeroizing<[u8; 32]>,
}

impl core::fmt::Debug for SealedKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SealedKey").finish_non_exhaustive()
    }
}

impl SealedKey {
    pub fn from_master(master: &[u8]) -> PilotResult<Self> {
        if master.len() < 32 {
            return Err(PilotError::CryptoFailure(String::from(
                "master_key_too_short",
            )));
        }
        let mut enc_mac = HmacSha256::new_from_slice(master)
            .map_err(|_| PilotError::CryptoFailure(String::from("hmac_init")))?;
        enc_mac.update(b"nuxiva-pilot-enc-v1");
        let enc_bytes: [u8; 32] = enc_mac.finalize().into_bytes().into();

        let mut auth_mac = HmacSha256::new_from_slice(master)
            .map_err(|_| PilotError::CryptoFailure(String::from("hmac_init")))?;
        auth_mac.update(b"nuxiva-pilot-mac-v1");
        let mac_bytes: [u8; 32] = auth_mac.finalize().into_bytes().into();

        Ok(Self {
            enc_key: Zeroizing::new(enc_bytes),
            mac_key: Zeroizing::new(mac_bytes),
        })
    }

    pub fn generate() -> PilotResult<Self> {
        let mut raw = Zeroizing::new([0u8; 32]);
        getrandom::fill(raw.as_mut())
            .map_err(|_| PilotError::CryptoFailure(String::from("entropy_unavailable")))?;
        Self::from_master(raw.as_ref())
    }

    pub fn seal(&self, plaintext: &[u8]) -> PilotResult<String> {
        let mut iv = [0u8; 16];
        getrandom::fill(&mut iv)
            .map_err(|_| PilotError::CryptoFailure(String::from("iv_entropy_unavailable")))?;

        let enc = Aes256CbcEnc::new_from_slices(self.enc_key.as_ref(), &iv)
            .map_err(|_| PilotError::CryptoFailure(String::from("cipher_init")))?;
        let mut ciphertext = enc.encrypt_padded_vec_mut::<Pkcs7>(plaintext);

        let mut mac = HmacSha256::new_from_slice(self.mac_key.as_ref())
            .map_err(|_| PilotError::CryptoFailure(String::from("mac_init")))?;
        mac.update(&iv);
        mac.update(&ciphertext);
        let tag = mac.finalize().into_bytes();

        let mut payload =
            Vec::with_capacity(16usize.saturating_add(ciphertext.len()).saturating_add(32));
        payload.extend_from_slice(&iv);
        payload.extend_from_slice(&ciphertext);
        payload.extend_from_slice(&tag);
        ciphertext.zeroize();

        let encoded = STANDARD.encode(&payload);
        payload.zeroize();
        Ok(encoded)
    }

    pub fn open(&self, token: &str) -> PilotResult<Zeroizing<Vec<u8>>> {
        let mut raw = STANDARD
            .decode(token.as_bytes())
            .map_err(|_| PilotError::CryptoFailure(String::from("invalid_base64")))?;
        if raw.len() < 48 {
            raw.zeroize();
            return Err(PilotError::CryptoFailure(String::from("payload_too_short")));
        }

        let split_mac = raw.len().saturating_sub(32);
        let body = raw
            .get(..split_mac)
            .ok_or_else(|| PilotError::CryptoFailure(String::from("slice_bounds")))?;
        let tag = raw
            .get(split_mac..)
            .ok_or_else(|| PilotError::CryptoFailure(String::from("slice_bounds")))?;

        let mut mac = HmacSha256::new_from_slice(self.mac_key.as_ref())
            .map_err(|_| PilotError::CryptoFailure(String::from("mac_init")))?;
        mac.update(body);
        let expected = mac.finalize().into_bytes();
        if !bool::from(expected.as_slice().ct_eq(tag)) {
            raw.zeroize();
            return Err(PilotError::CryptoFailure(String::from("mac_mismatch")));
        }

        let iv = body
            .get(..16)
            .ok_or_else(|| PilotError::CryptoFailure(String::from("iv_bounds")))?;
        let ct = body
            .get(16..)
            .ok_or_else(|| PilotError::CryptoFailure(String::from("ct_bounds")))?;
        let dec = Aes256CbcDec::new_from_slices(self.enc_key.as_ref(), iv)
            .map_err(|_| PilotError::CryptoFailure(String::from("cipher_init")))?;
        let plain = dec
            .decrypt_padded_vec_mut::<Pkcs7>(ct)
            .map_err(|_| PilotError::CryptoFailure(String::from("decrypt_failed")))?;
        raw.zeroize();
        Ok(Zeroizing::new(plain))
    }
}
