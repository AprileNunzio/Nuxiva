use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub min: [i32; 3],
    pub max: [i32; 3],
}

impl Region {
    #[must_use]
    pub fn contains(&self, point: [i32; 3]) -> bool {
        self.min
            .iter()
            .zip(self.max.iter())
            .zip(point.iter())
            .all(|((low, high), p)| p >= low && p <= high)
    }
}

#[derive(Debug, Clone)]
pub struct Envelope {
    pub max_speed_mm_s: u32,
    pub max_force_dn: u32,
    pub workspace: Region,
    pub forbidden: Vec<Region>,
    pub max_commands_per_s: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionCommand {
    pub target: [i32; 3],
    pub speed_mm_s: u32,
    pub force_dn: u32,
}

#[derive(Debug)]
pub struct SafetyController {
    envelope: Envelope,
    window_start_ms: u64,
    count: u32,
}

impl SafetyController {
    #[must_use]
    pub const fn new(envelope: Envelope) -> Self {
        Self {
            envelope,
            window_start_ms: 0,
            count: 0,
        }
    }

    pub fn check(&mut self, command: &MotionCommand, now_ms: u64) -> SolarResult<()> {
        if now_ms.saturating_sub(self.window_start_ms) >= 1_000 {
            self.window_start_ms = now_ms;
            self.count = 0;
        }
        self.count = self.count.saturating_add(1);
        if self.count > self.envelope.max_commands_per_s {
            return Err(SolarError::limit("solar.error.safety.rate"));
        }
        if command.speed_mm_s > self.envelope.max_speed_mm_s {
            return Err(SolarError::denied("solar.error.safety.speed"));
        }
        if command.force_dn > self.envelope.max_force_dn {
            return Err(SolarError::denied("solar.error.safety.force"));
        }
        if !self.envelope.workspace.contains(command.target) {
            return Err(SolarError::denied("solar.error.safety.workspace"));
        }
        if self
            .envelope
            .forbidden
            .iter()
            .any(|r| r.contains(command.target))
        {
            return Err(SolarError::denied("solar.error.safety.forbidden"));
        }
        Ok(())
    }
}
