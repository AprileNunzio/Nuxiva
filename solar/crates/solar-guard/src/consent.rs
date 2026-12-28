use serde::{Deserialize, Serialize};
use solar_domain::{ProjectId, SolarResult};

use crate::capability::Capability;
use crate::risk::Risk;

pub const CONSENT_TTL_MS: u64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Once,
    Session,
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Deny,
    Allow(Scope),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConsentRequest {
    pub project: ProjectId,
    pub capability: Capability,
    pub risk: Risk,
    pub allowed_scopes: Vec<Scope>,
    pub requested_ms: u64,
    pub confirm_delay_ms: u64,
}

pub trait ConsentPrompt: Send + Sync {
    fn ask(&self, request: &ConsentRequest) -> SolarResult<Answer>;
}

#[must_use]
pub fn scopes_for(risk: Risk) -> Vec<Scope> {
    match risk {
        Risk::Contained | Risk::Personal => vec![Scope::Once, Scope::Session, Scope::Project],
        Risk::Files | Risk::Critical => vec![Scope::Once],
    }
}

#[must_use]
pub const fn confirm_delay(risk: Risk) -> u64 {
    match risk {
        Risk::Critical => 2000,
        _ => 0,
    }
}
