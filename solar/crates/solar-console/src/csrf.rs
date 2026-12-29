use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone)]
pub struct CsrfGuard {
    key: [u8; 32],
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl CsrfGuard {
    #[must_use]
    pub const fn new(key: [u8; 32]) -> Self {
        Self { key }
    }

    #[must_use]
    pub fn issue(&self, session: &str) -> String {
        blake3::keyed_hash(&self.key, session.as_bytes())
            .to_hex()
            .to_string()
    }

    pub fn verify(&self, session: &str, token: &str) -> SolarResult<()> {
        if constant_time_eq(self.issue(session).as_bytes(), token.as_bytes()) {
            Ok(())
        } else {
            Err(SolarError::denied("solar.error.console.csrf"))
        }
    }
}
