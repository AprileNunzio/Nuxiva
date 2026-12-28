use core::fmt;

use solar_domain::{Entropy, SolarResult};
use zeroize::Zeroizing;

pub struct Key(Zeroizing<[u8; 32]>);

impl Key {
    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn generate(entropy: &dyn Entropy) -> SolarResult<Self> {
        let mut bytes = Zeroizing::new([0u8; 32]);
        entropy.fill(bytes.as_mut_slice())?;
        Ok(Self(bytes))
    }

    pub(crate) fn expose(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(redacted)")
    }
}

pub trait KeySource {
    fn key(&self) -> SolarResult<Key>;
}

pub struct StaticKeySource([u8; 32]);

impl StaticKeySource {
    #[must_use]
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl fmt::Debug for StaticKeySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StaticKeySource(redacted)")
    }
}

impl KeySource for StaticKeySource {
    fn key(&self) -> SolarResult<Key> {
        Ok(Key::from_bytes(self.0))
    }
}
