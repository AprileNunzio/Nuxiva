use crate::error::{FirmwareError, FirmwareResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_level: u8,
    pub max_on_ms: u64,
    pub heartbeat_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guard {
    allowed: Vec<String>,
    limits: Limits,
    level: u8,
    on_since: Option<u64>,
    last_beat: u64,
}

impl Guard {
    #[must_use]
    pub fn new(allowed: &[&str], limits: Limits, now: u64) -> Self {
        Self {
            allowed: allowed.iter().map(|name| (*name).to_owned()).collect(),
            limits,
            level: 0,
            on_since: None,
            last_beat: now,
        }
    }

    #[must_use]
    pub const fn level(&self) -> u8 {
        self.level
    }

    pub fn heartbeat(&mut self, now: u64) {
        self.last_beat = now;
    }

    pub fn command(&mut self, name: &str, level: u8, now: u64) -> FirmwareResult<u8> {
        if !self.allowed.iter().any(|allowed| allowed == name) || level > self.limits.max_level {
            return Err(FirmwareError::Actuator);
        }
        if level == 0 {
            self.on_since = None;
        } else if self.on_since.is_none() {
            self.on_since = Some(now);
        }
        self.level = level;
        self.last_beat = now;
        Ok(self.level)
    }

    pub fn tick(&mut self, now: u64) -> bool {
        let silent = now.saturating_sub(self.last_beat) > self.limits.heartbeat_ms;
        let too_long = self
            .on_since
            .is_some_and(|since| now.saturating_sub(since) > self.limits.max_on_ms);
        if self.level > 0 && (silent || too_long) {
            self.level = 0;
            self.on_since = None;
            return true;
        }
        false
    }
}
