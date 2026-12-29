use serde_json::json;
use solar_domain::{ErrorKind, SolarError, SolarResult};

use crate::bus::EventBus;
use crate::event::{Event, Topic};

pub const ERROR_TOPIC: &str = "solar.error.reported";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl Severity {
    #[must_use]
    pub const fn of(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::Invalid | ErrorKind::NotFound | ErrorKind::Conflict => Self::Info,
            ErrorKind::Limit | ErrorKind::Io => Self::Warning,
            ErrorKind::Denied | ErrorKind::Integrity | ErrorKind::Crypto => Self::Critical,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GlobalErrorHandler {
    bus: EventBus,
}

impl GlobalErrorHandler {
    #[must_use]
    pub const fn new(bus: EventBus) -> Self {
        Self { bus }
    }

    pub fn report(&self, source: &str, error: &SolarError, at_ms: u64) -> SolarResult<Severity> {
        let severity = Severity::of(error.kind());
        let payload = json!({
            "source": source,
            "key": error.key(),
            "severity": severity.label(),
        });
        let event = Event::new(Topic::parse(ERROR_TOPIC)?, 1, at_ms, payload)?;
        self.bus.publish(&event)?;
        Ok(severity)
    }
}
