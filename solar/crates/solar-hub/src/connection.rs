use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};

use crate::audit::AuditLog;

const MAX_CONNECTIONS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Read,
    Write,
    Admin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub service: String,
    pub account: String,
    pub granted: Level,
}

#[derive(Debug, Clone)]
pub struct ToolCall<'a> {
    pub service: &'a str,
    pub account: &'a str,
    pub tool: &'a str,
    pub needs: Level,
    pub consent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    NeedsConsent,
}

#[derive(Debug, Default)]
pub struct Hub {
    connections: BTreeMap<(String, String), Connection>,
    audit: AuditLog,
}

fn ident(raw: &str) -> bool {
    (1..=48).contains(&raw.len())
        && raw.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'@' | b'.')
        })
}

impl Hub {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn connect(&mut self, connection: Connection, at_ms: u64) -> SolarResult<()> {
        if !ident(&connection.service) || !ident(&connection.account) {
            return Err(SolarError::invalid("solar.error.hub.identifier"));
        }
        if self.connections.len() >= MAX_CONNECTIONS {
            return Err(SolarError::limit("solar.error.hub.too_many"));
        }
        let slot = (connection.service.clone(), connection.account.clone());
        if self.connections.contains_key(&slot) {
            return Err(SolarError::conflict("solar.error.hub.duplicate"));
        }
        self.audit
            .append(at_ms, &format!("connect:{}:{}", slot.0, slot.1))?;
        self.connections.insert(slot, connection);
        Ok(())
    }

    pub fn authorize(&mut self, call: &ToolCall<'_>, at_ms: u64) -> SolarResult<Verdict> {
        let connection = self
            .connections
            .get(&(call.service.to_owned(), call.account.to_owned()))
            .ok_or_else(|| SolarError::not_found("solar.error.hub.unknown_connection"))?;
        if call.needs > connection.granted {
            self.audit.append(
                at_ms,
                &format!("deny:{}:{}:{}", call.service, call.account, call.tool),
            )?;
            return Err(SolarError::denied("solar.error.hub.level"));
        }
        if call.needs >= Level::Write && !call.consent {
            return Ok(Verdict::NeedsConsent);
        }
        self.audit.append(
            at_ms,
            &format!("allow:{}:{}:{}", call.service, call.account, call.tool),
        )?;
        Ok(Verdict::Allowed)
    }

    pub fn connections(&self) -> impl Iterator<Item = &Connection> {
        self.connections.values()
    }

    pub fn restore(connections: Vec<Connection>, audit: AuditLog) -> SolarResult<Self> {
        if connections.len() > MAX_CONNECTIONS {
            return Err(SolarError::limit("solar.error.hub.too_many"));
        }
        let mut map = BTreeMap::new();
        for connection in connections {
            if !ident(&connection.service) || !ident(&connection.account) {
                return Err(SolarError::invalid("solar.error.hub.identifier"));
            }
            let slot = (connection.service.clone(), connection.account.clone());
            if map.insert(slot, connection).is_some() {
                return Err(SolarError::conflict("solar.error.hub.duplicate"));
            }
        }
        Ok(Self {
            connections: map,
            audit,
        })
    }

    #[must_use]
    pub const fn audit(&self) -> &AuditLog {
        &self.audit
    }
}
