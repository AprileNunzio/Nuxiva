use solar_domain::{Entropy, SolarError, SolarResult};
use solar_node::NodeId;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use zeroize::Zeroize;

use crate::rng::PooledRng;

const CODE_DIGITS: usize = 8;
const MAX_MESSAGE: usize = 128;
const CONTEXT: &str = "nuxiva pairing session v1";

#[derive(Clone, PartialEq, Eq)]
pub struct PairingCode(String);

impl core::fmt::Debug for PairingCode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("PairingCode(***)")
    }
}

impl PairingCode {
    pub fn generate(entropy: &dyn Entropy) -> SolarResult<Self> {
        const LIMIT: u32 = u32::MAX - (u32::MAX % 100_000_000);
        for _ in 0..16 {
            let mut buf = [0u8; 4];
            entropy.fill(&mut buf)?;
            let value = u32::from_le_bytes(buf);
            if value < LIMIT {
                let digits = value % 100_000_000;
                return Ok(Self(format!("{digits:08}")));
            }
        }
        Err(SolarError::crypto("solar.error.pairing.entropy"))
    }

    pub fn parse(raw: &str) -> SolarResult<Self> {
        let clean: String = raw
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect();
        if clean.len() == CODE_DIGITS && clean.bytes().all(|b| b.is_ascii_digit()) {
            Ok(Self(clean))
        } else {
            Err(SolarError::invalid("solar.error.pairing.code_format"))
        }
    }

    #[must_use]
    pub fn display(&self) -> String {
        let (head, tail) = self.0.split_at(4);
        format!("{head}-{tail}")
    }
}

impl Drop for PairingCode {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Node,
    Coordinator,
}

pub struct PakeState {
    role: Role,
    state: Spake2<Ed25519Group>,
    own_message: Vec<u8>,
}

impl core::fmt::Debug for PakeState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PakeState")
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct SessionKey([u8; 32]);

impl core::fmt::Debug for SessionKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("SessionKey(***)")
    }
}

impl Drop for SessionKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl SessionKey {
    pub(crate) const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    #[must_use]
    pub fn tag(&self, role: Role, transcript: &[u8; 32]) -> [u8; 32] {
        let label: &[u8] = match role {
            Role::Node => b"confirm node",
            Role::Coordinator => b"confirm coordinator",
        };
        let mut hasher = blake3::Hasher::new_keyed(&self.0);
        hasher.update(label);
        hasher.update(transcript);
        *hasher.finalize().as_bytes()
    }

    #[must_use]
    pub fn check(&self, role: Role, transcript: &[u8; 32], tag: &[u8; 32]) -> bool {
        blake3::Hash::from_bytes(self.tag(role, transcript)) == blake3::Hash::from_bytes(*tag)
    }
}

pub fn start(
    role: Role,
    code: &PairingCode,
    node: &NodeId,
    coordinator: &NodeId,
    entropy: &dyn Entropy,
) -> SolarResult<PakeState> {
    let pool = PooledRng::new(entropy)?;
    let password = Password::new(code.0.as_bytes());
    let id_a = Identity::new(node.as_bytes());
    let id_b = Identity::new(coordinator.as_bytes());
    let (state, own_message) = match role {
        Role::Node => {
            Spake2::<Ed25519Group>::start_a_with_rng(&password, &id_a, &id_b, pool.handle())
        }
        Role::Coordinator => {
            Spake2::<Ed25519Group>::start_b_with_rng(&password, &id_a, &id_b, pool.handle())
        }
    };
    pool.finish()?;
    Ok(PakeState {
        role,
        state,
        own_message,
    })
}

impl PakeState {
    #[must_use]
    pub fn message(&self) -> &[u8] {
        &self.own_message
    }

    pub fn finish(self, peer_message: &[u8]) -> SolarResult<(SessionKey, [u8; 32])> {
        if peer_message.is_empty() || peer_message.len() > MAX_MESSAGE {
            return Err(SolarError::invalid("solar.error.pairing.message"));
        }
        let shared = self
            .state
            .finish(peer_message)
            .map_err(|_| SolarError::crypto("solar.error.pairing.exchange"))?;
        let (node_msg, coord_msg) = match self.role {
            Role::Node => (self.own_message.as_slice(), peer_message),
            Role::Coordinator => (peer_message, self.own_message.as_slice()),
        };
        let mut transcript = blake3::Hasher::new();
        transcript.update(
            &u32::try_from(node_msg.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        transcript.update(node_msg);
        transcript.update(coord_msg);
        let transcript = *transcript.finalize().as_bytes();
        let mut hasher = blake3::Hasher::new_derive_key(CONTEXT);
        hasher.update(&shared);
        hasher.update(&transcript);
        Ok((SessionKey(*hasher.finalize().as_bytes()), transcript))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PairingWindow {
    opened_ms: u64,
    duration_ms: u64,
    attempts_left: u8,
}

pub const WINDOW_MS: u64 = 120_000;
pub const MAX_ATTEMPTS: u8 = 5;

impl PairingWindow {
    pub fn open(now_ms: u64, physical_presence: bool) -> SolarResult<Self> {
        if !physical_presence {
            return Err(SolarError::denied("solar.error.pairing.presence"));
        }
        Ok(Self {
            opened_ms: now_ms,
            duration_ms: WINDOW_MS,
            attempts_left: MAX_ATTEMPTS,
        })
    }

    pub fn attempt(&mut self, now_ms: u64) -> SolarResult<()> {
        if now_ms.saturating_sub(self.opened_ms) > self.duration_ms {
            self.attempts_left = 0;
            return Err(SolarError::denied("solar.error.pairing.window_closed"));
        }
        if self.attempts_left == 0 {
            return Err(SolarError::denied("solar.error.pairing.locked"));
        }
        self.attempts_left = self.attempts_left.saturating_sub(1);
        Ok(())
    }

    pub fn close(&mut self) {
        self.attempts_left = 0;
    }

    #[must_use]
    pub const fn attempts_left(&self) -> u8 {
        self.attempts_left
    }
}
