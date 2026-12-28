use std::collections::HashMap;
use std::sync::Arc;

use solar_domain::{Clock, ExecMode, ProjectId, SolarError, SolarResult};

use crate::audit::{AuditChain, Outcome};
use crate::capability::Capability;
use crate::consent::{
    Answer, CONSENT_TTL_MS, ConsentPrompt, ConsentRequest, Scope, confirm_delay, scopes_for,
};
use crate::grants::GrantBook;
use crate::risk::{Risk, effective_risk};
use crate::sink::AuditSink;

const MAX_DENIALS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    User,
    Agent,
    External,
}

impl Actor {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Agent => "agent",
            Self::External => "external",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Context {
    pub project: ProjectId,
    pub mode: ExecMode,
    pub direct_until_ms: Option<u64>,
    pub actor: Actor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Policy,
    Grant,
    Consent(Scope),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authorization {
    pub key: String,
    pub risk: Risk,
    pub mode: ExecMode,
    pub source: Source,
    pub at_ms: u64,
}

pub struct Guard {
    clock: Arc<dyn Clock>,
    prompt: Arc<dyn ConsentPrompt>,
    sink: Box<dyn AuditSink>,
    chain: AuditChain,
    grants: GrantBook,
    denials: HashMap<(ProjectId, String), u32>,
}

impl core::fmt::Debug for Guard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Guard")
    }
}

impl Guard {
    #[must_use]
    pub fn new(
        clock: Arc<dyn Clock>,
        prompt: Arc<dyn ConsentPrompt>,
        sink: Box<dyn AuditSink>,
        chain: AuditChain,
    ) -> Self {
        Self {
            clock,
            prompt,
            sink,
            chain,
            grants: GrantBook::default(),
            denials: HashMap::new(),
        }
    }

    pub fn grants(&mut self) -> &mut GrantBook {
        &mut self.grants
    }

    fn record(
        &mut self,
        ctx: &Context,
        event: &str,
        key: &str,
        outcome: Outcome,
    ) -> SolarResult<()> {
        let entry = self.chain.next(
            self.clock.now_ms(),
            ctx.project,
            ctx.actor.as_str(),
            event,
            key,
            outcome,
        )?;
        self.sink.append(&entry)
    }

    pub fn report(
        &mut self,
        ctx: &Context,
        capability: &Capability,
        success: bool,
    ) -> SolarResult<()> {
        let outcome = if success {
            Outcome::Executed
        } else {
            Outcome::Failed
        };
        self.record(ctx, "solar.audit.exec", &capability.key(), outcome)
    }

    fn deny(&mut self, ctx: &Context, key: &str, reason: &'static str) -> SolarError {
        match self.record(ctx, reason, key, Outcome::Denied) {
            Ok(()) => SolarError::denied(reason),
            Err(audit) => audit,
        }
    }

    pub fn authorize(
        &mut self,
        ctx: &Context,
        capability: &Capability,
    ) -> SolarResult<Authorization> {
        let now = self.clock.now_ms();
        let key = capability.key();
        let mode = match (ctx.mode, ctx.direct_until_ms) {
            (ExecMode::Direct, Some(until)) if now < until => ExecMode::Direct,
            _ => ExecMode::Sandbox,
        };
        let mut risk = effective_risk(capability, mode);
        if ctx.actor == Actor::External {
            risk = risk.max(Risk::Personal);
        }
        let allow = |source| Authorization {
            key: key.clone(),
            risk,
            mode,
            source,
            at_ms: now,
        };
        if risk == Risk::Contained {
            self.record(ctx, "solar.audit.allow_policy", &key, Outcome::Allowed)?;
            return Ok(allow(Source::Policy));
        }
        if risk < Risk::Files && self.grants.covers(ctx.project, &key) {
            self.record(ctx, "solar.audit.allow_grant", &key, Outcome::Allowed)?;
            return Ok(allow(Source::Grant));
        }
        let pair = (ctx.project, key.clone());
        if self.denials.get(&pair).copied().unwrap_or(0) >= MAX_DENIALS {
            return Err(self.deny(ctx, &key, "solar.error.guard.fatigue"));
        }
        let request = ConsentRequest {
            project: ctx.project,
            capability: capability.clone(),
            risk,
            allowed_scopes: scopes_for(risk),
            requested_ms: now,
            confirm_delay_ms: confirm_delay(risk),
        };
        self.record(ctx, "solar.audit.consent_asked", &key, Outcome::Asked)?;
        let answer = self.prompt.ask(&request)?;
        let answered = self.clock.now_ms();
        let elapsed = answered.saturating_sub(now);
        let scope = match answer {
            Answer::Deny => None,
            Answer::Allow(scope) => Some(scope),
        };
        let reason = match scope {
            None => Some("solar.error.guard.denied"),
            Some(_) if elapsed > CONSENT_TTL_MS => Some("solar.error.guard.expired"),
            Some(_) if elapsed < request.confirm_delay_ms => Some("solar.error.guard.too_fast"),
            Some(s) if !request.allowed_scopes.contains(&s) => Some("solar.error.guard.scope"),
            Some(_) => None,
        };
        if let Some(reason) = reason {
            let count = self.denials.entry(pair).or_insert(0);
            *count = count.saturating_add(1);
            return Err(self.deny(ctx, &key, reason));
        }
        let scope = scope.unwrap_or(Scope::Once);
        self.denials.remove(&pair);
        self.grants.add(ctx.project, &key, scope);
        self.record(ctx, "solar.audit.consent_given", &key, Outcome::Allowed)?;
        Ok(Authorization {
            key,
            risk,
            mode,
            source: Source::Consent(scope),
            at_ms: answered,
        })
    }
}
