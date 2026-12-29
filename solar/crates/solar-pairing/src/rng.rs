use std::cell::Cell;

use rand_core::{CryptoRng, Error, RngCore};
use solar_domain::{Entropy, SolarError, SolarResult};

const POOL: usize = 256;

#[derive(Debug)]
pub struct PooledRng {
    pool: [u8; POOL],
    used: Cell<usize>,
    exhausted: Cell<bool>,
}

impl PooledRng {
    pub fn new(entropy: &dyn Entropy) -> SolarResult<Self> {
        let mut pool = [0u8; POOL];
        entropy.fill(&mut pool)?;
        Ok(Self {
            pool,
            used: Cell::new(0),
            exhausted: Cell::new(false),
        })
    }

    pub fn finish(&self) -> SolarResult<()> {
        if self.exhausted.get() {
            Err(SolarError::crypto("solar.error.pairing.entropy"))
        } else {
            Ok(())
        }
    }

    fn take(&self, dest: &mut [u8]) -> bool {
        let start = self.used.get();
        let end = start.saturating_add(dest.len());
        if let Some(slice) = self.pool.get(start..end) {
            dest.copy_from_slice(slice);
            self.used.set(end);
            true
        } else {
            dest.fill(0);
            self.exhausted.set(true);
            false
        }
    }
}

impl Drop for PooledRng {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.pool);
    }
}

struct Borrowed<'a>(&'a PooledRng);

impl RngCore for Borrowed<'_> {
    fn next_u32(&mut self) -> u32 {
        let mut buf = [0u8; 4];
        self.fill_bytes(&mut buf);
        u32::from_le_bytes(buf)
    }

    fn next_u64(&mut self) -> u64 {
        let mut buf = [0u8; 8];
        self.fill_bytes(&mut buf);
        u64::from_le_bytes(buf)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.0.take(dest);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Error> {
        if self.0.take(dest) {
            Ok(())
        } else {
            Err(Error::from(core::num::NonZeroU32::MIN))
        }
    }
}

impl CryptoRng for Borrowed<'_> {}

impl PooledRng {
    pub fn handle(&self) -> impl RngCore + CryptoRng + '_ {
        Borrowed(self)
    }
}
