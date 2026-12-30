use aes::Aes128;
use ccm::Ccm;
use ccm::aead::{Aead, KeyInit, Payload};
use ccm::consts::{U8, U13};
use hkdf::Hkdf;
use sha2::Sha256;
use solar_domain::{SolarError, SolarResult};
use zeroize::Zeroize;

type Cipher = Ccm<Aes128, U8, U13>;

const ALG_AES_CCM_16_64_128: u8 = 10;
const KEY_LEN: usize = 16;
const NONCE_LEN: usize = 13;
const MAX_PIV: u64 = (1 << 40) - 1;
const MAX_ID: usize = 7;
const WINDOW: u64 = 32;

fn crypto() -> SolarError {
    SolarError::crypto("solar.error.integrations.oscore")
}

fn bstr(out: &mut Vec<u8>, data: &[u8]) {
    match u8::try_from(data.len()) {
        Ok(len) if len < 24 => out.push(0x40 | len),
        Ok(len) => out.extend_from_slice(&[0x58, len]),
        Err(_) => {
            let len = u16::try_from(data.len()).unwrap_or(u16::MAX);
            out.push(0x59);
            out.extend_from_slice(&len.to_be_bytes());
        }
    }
    out.extend_from_slice(data);
}

fn info(id: &[u8], kind: &str, length: u8) -> Vec<u8> {
    let mut out = vec![0x85];
    bstr(&mut out, id);
    out.push(0xf6);
    out.push(ALG_AES_CCM_16_64_128);
    out.push(0x60 | u8::try_from(kind.len()).unwrap_or(0));
    out.extend_from_slice(kind.as_bytes());
    out.push(length);
    out
}

fn aad(request_kid: &[u8], request_piv: &[u8]) -> Vec<u8> {
    let mut external = vec![0x85, 0x01, 0x81, ALG_AES_CCM_16_64_128];
    bstr(&mut external, request_kid);
    bstr(&mut external, request_piv);
    external.push(0x40);
    let mut out = vec![0x83, 0x68];
    out.extend_from_slice(b"Encrypt0");
    out.push(0x40);
    bstr(&mut out, &external);
    out
}

fn piv_bytes(value: u64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let skip = bytes.iter().take_while(|b| **b == 0).count().min(7);
    bytes.get(skip..).unwrap_or(&[0]).to_vec()
}

fn piv_value(piv: &[u8]) -> u64 {
    piv.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
}

fn nonce(common_iv: &[u8; NONCE_LEN], id: &[u8], piv: &[u8]) -> [u8; NONCE_LEN] {
    let mut out = [0u8; NONCE_LEN];
    if let Some(slot) = out.first_mut() {
        *slot = u8::try_from(id.len()).unwrap_or(0);
    }
    let id_start = 8usize.saturating_sub(id.len());
    for (offset, byte) in id.iter().enumerate() {
        if let Some(slot) = out.get_mut(id_start.saturating_add(offset)) {
            *slot = *byte;
        }
    }
    let piv_start = NONCE_LEN.saturating_sub(piv.len());
    for (offset, byte) in piv.iter().enumerate() {
        if let Some(slot) = out.get_mut(piv_start.saturating_add(offset)) {
            *slot = *byte;
        }
    }
    for (slot, mask) in out.iter_mut().zip(common_iv) {
        *slot ^= *mask;
    }
    out
}

fn seal(
    key: &[u8; KEY_LEN],
    nonce: &[u8; NONCE_LEN],
    aad: &[u8],
    data: &[u8],
) -> SolarResult<Vec<u8>> {
    let cipher = Cipher::new(key.into());
    cipher
        .encrypt(nonce.into(), Payload { msg: data, aad })
        .map_err(|_| crypto())
}

fn open(
    key: &[u8; KEY_LEN],
    nonce: &[u8; NONCE_LEN],
    aad: &[u8],
    data: &[u8],
) -> SolarResult<Vec<u8>> {
    let cipher = Cipher::new(key.into());
    cipher
        .decrypt(nonce.into(), Payload { msg: data, aad })
        .map_err(|_| crypto())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protected {
    pub option: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

#[derive(Debug)]
pub struct Context {
    sender_id: Vec<u8>,
    recipient_id: Vec<u8>,
    sender_key: [u8; KEY_LEN],
    recipient_key: [u8; KEY_LEN],
    common_iv: [u8; NONCE_LEN],
    sender_seq: u64,
    highest_seen: Option<u64>,
    seen_mask: u64,
}

impl Drop for Context {
    fn drop(&mut self) {
        self.sender_key.zeroize();
        self.recipient_key.zeroize();
        self.common_iv.zeroize();
    }
}

impl Context {
    pub fn derive(
        master_secret: &[u8],
        master_salt: &[u8],
        sender_id: &[u8],
        recipient_id: &[u8],
    ) -> SolarResult<Self> {
        if master_secret.len() < KEY_LEN
            || sender_id.len() > MAX_ID
            || recipient_id.len() > MAX_ID
            || sender_id == recipient_id
        {
            return Err(crypto());
        }
        let salt = (!master_salt.is_empty()).then_some(master_salt);
        let hkdf = Hkdf::<Sha256>::new(salt, master_secret);
        let mut sender_key = [0u8; KEY_LEN];
        let mut recipient_key = [0u8; KEY_LEN];
        let mut common_iv = [0u8; NONCE_LEN];
        hkdf.expand(&info(sender_id, "Key", 16), &mut sender_key)
            .map_err(|_| crypto())?;
        hkdf.expand(&info(recipient_id, "Key", 16), &mut recipient_key)
            .map_err(|_| crypto())?;
        hkdf.expand(&info(&[], "IV", 13), &mut common_iv)
            .map_err(|_| crypto())?;
        Ok(Self {
            sender_id: sender_id.to_vec(),
            recipient_id: recipient_id.to_vec(),
            sender_key,
            recipient_key,
            common_iv,
            sender_seq: 0,
            highest_seen: None,
            seen_mask: 0,
        })
    }

    #[must_use]
    pub const fn sender_key(&self) -> &[u8; KEY_LEN] {
        &self.sender_key
    }

    #[must_use]
    pub const fn recipient_key(&self) -> &[u8; KEY_LEN] {
        &self.recipient_key
    }

    #[must_use]
    pub const fn common_iv(&self) -> &[u8; NONCE_LEN] {
        &self.common_iv
    }

    pub fn protect_request(&mut self, plaintext: &[u8]) -> SolarResult<Protected> {
        if self.sender_seq > MAX_PIV {
            return Err(SolarError::limit(
                "solar.error.integrations.oscore_exhausted",
            ));
        }
        let piv = piv_bytes(self.sender_seq);
        let nonce = nonce(&self.common_iv, &self.sender_id, &piv);
        let ciphertext = seal(
            &self.sender_key,
            &nonce,
            &aad(&self.sender_id, &piv),
            plaintext,
        )?;
        self.sender_seq = self.sender_seq.saturating_add(1);
        let flags = 0x08 | u8::try_from(piv.len()).map_err(|_| crypto())?;
        let mut option = vec![flags];
        option.extend_from_slice(&piv);
        option.extend_from_slice(&self.sender_id);
        Ok(Protected { option, ciphertext })
    }

    pub fn unprotect_request(
        &mut self,
        option: &[u8],
        ciphertext: &[u8],
    ) -> SolarResult<(Vec<u8>, Vec<u8>)> {
        let (&flags, rest) = option.split_first().ok_or_else(crypto)?;
        let piv_len = usize::from(flags & 0x07);
        if flags & 0xe0 != 0 || flags & 0x08 == 0 || piv_len == 0 || piv_len > 5 {
            return Err(crypto());
        }
        let piv = rest.get(..piv_len).ok_or_else(crypto)?;
        let kid = rest.get(piv_len..).ok_or_else(crypto)?;
        if kid != self.recipient_id.as_slice() {
            return Err(crypto());
        }
        let value = piv_value(piv);
        self.check_replay(value)?;
        let nonce = nonce(&self.common_iv, kid, piv);
        let plain = open(&self.recipient_key, &nonce, &aad(kid, piv), ciphertext)?;
        self.accept(value);
        Ok((plain, piv.to_vec()))
    }

    pub fn protect_response(&self, request_piv: &[u8], plaintext: &[u8]) -> SolarResult<Vec<u8>> {
        let nonce = nonce(&self.common_iv, &self.recipient_id, request_piv);
        seal(
            &self.sender_key,
            &nonce,
            &aad(&self.recipient_id, request_piv),
            plaintext,
        )
    }

    pub fn unprotect_response(
        &self,
        request_piv: &[u8],
        ciphertext: &[u8],
    ) -> SolarResult<Vec<u8>> {
        let nonce = nonce(&self.common_iv, &self.sender_id, request_piv);
        open(
            &self.recipient_key,
            &nonce,
            &aad(&self.sender_id, request_piv),
            ciphertext,
        )
    }

    fn check_replay(&self, value: u64) -> SolarResult<()> {
        let Some(top) = self.highest_seen else {
            return Ok(());
        };
        if value > top {
            return Ok(());
        }
        let age = top.saturating_sub(value);
        if age >= WINDOW || self.seen_mask & (1u64 << age) != 0 {
            return Err(SolarError::denied("solar.error.integrations.oscore_replay"));
        }
        Ok(())
    }

    fn accept(&mut self, value: u64) {
        match self.highest_seen {
            Some(top) if value <= top => {
                self.seen_mask |= 1u64 << top.saturating_sub(value);
            }
            Some(top) => {
                let shift = value.saturating_sub(top);
                self.seen_mask = if shift >= 64 {
                    0
                } else {
                    self.seen_mask << shift
                };
                self.seen_mask |= 1;
                self.highest_seen = Some(value);
            }
            None => {
                self.seen_mask = 1;
                self.highest_seen = Some(value);
            }
        }
    }
}
