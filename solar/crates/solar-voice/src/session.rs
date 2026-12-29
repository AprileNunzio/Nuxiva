use solar_domain::{SolarError, SolarResult};

const MAX_LISTEN_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Listening { since_ms: u64 },
    Processing,
}

#[derive(Debug, Clone, Copy)]
pub struct VoiceSession {
    phase: Phase,
}

impl Default for VoiceSession {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceSession {
    #[must_use]
    pub const fn new() -> Self {
        Self { phase: Phase::Idle }
    }

    #[must_use]
    pub const fn phase(self) -> Phase {
        self.phase
    }

    pub fn start(&mut self, now_ms: u64) -> SolarResult<()> {
        match self.phase {
            Phase::Idle => {
                self.phase = Phase::Listening { since_ms: now_ms };
                Ok(())
            }
            _ => Err(SolarError::conflict("solar.error.voice.busy")),
        }
    }

    pub fn finish(&mut self, now_ms: u64) -> SolarResult<()> {
        match self.phase {
            Phase::Listening { since_ms } if now_ms.saturating_sub(since_ms) <= MAX_LISTEN_MS => {
                self.phase = Phase::Processing;
                Ok(())
            }
            Phase::Listening { .. } => {
                self.phase = Phase::Idle;
                Err(SolarError::limit("solar.error.voice.timeout"))
            }
            _ => Err(SolarError::conflict("solar.error.voice.not_listening")),
        }
    }

    pub const fn done(&mut self) {
        self.phase = Phase::Idle;
    }
}
