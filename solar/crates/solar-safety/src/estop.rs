use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionState {
    Enabled,
    Stopped,
}

#[derive(Debug)]
pub struct Watchdog {
    timeout_ms: u64,
    last_feed_ms: u64,
    latched: bool,
}

impl Watchdog {
    #[must_use]
    pub const fn new(timeout_ms: u64, now_ms: u64) -> Self {
        Self {
            timeout_ms,
            last_feed_ms: now_ms,
            latched: false,
        }
    }

    pub fn feed(&mut self, now_ms: u64) {
        if !self.latched {
            self.last_feed_ms = now_ms;
        }
    }

    pub fn trigger_stop(&mut self) {
        self.latched = true;
    }

    pub fn state(&mut self, now_ms: u64) -> MotionState {
        if now_ms.saturating_sub(self.last_feed_ms) > self.timeout_ms {
            self.latched = true;
        }
        if self.latched {
            MotionState::Stopped
        } else {
            MotionState::Enabled
        }
    }

    pub fn reset_physical(&mut self, button_pressed: bool, now_ms: u64) -> SolarResult<()> {
        if !button_pressed {
            return Err(SolarError::denied("solar.error.safety.reset_physical"));
        }
        self.latched = false;
        self.last_feed_ms = now_ms;
        Ok(())
    }
}
