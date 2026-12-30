use serde_json::{Value, json};
use solar_domain::{SolarError, SolarResult};
use solar_guard::{Capability, Outcome, read_file_entries};

use crate::controller::{Controller, text_of};

const AUDIT_TAIL: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentLine {
    pub id: u64,
    pub capability: String,
    pub risk: String,
    pub delay_ms: u64,
    pub project_scope: bool,
    pub session_scope: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentChoice {
    Deny,
    Once,
    Session,
    Project,
}

impl ConsentChoice {
    const fn wire(self) -> &'static str {
        match self {
            Self::Deny => "deny",
            Self::Once => "once",
            Self::Session => "session",
            Self::Project => "project",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobLine {
    pub id: String,
    pub title: String,
    pub state: String,
    pub class: String,
    pub reason: String,
    pub detail: String,
    pub needs_confirmation: bool,
    pub terminal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLine {
    pub seq: u64,
    pub at_ms: u64,
    pub actor: String,
    pub capability: String,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditView {
    pub lines: Vec<AuditLine>,
    pub total: usize,
    pub verified: bool,
}

fn field(value: &Value, pointer: &str) -> String {
    text_of(value, pointer).unwrap_or_default()
}

fn scope_listed(value: &Value, scope: &str) -> bool {
    value
        .get("scopes")
        .and_then(Value::as_array)
        .is_some_and(|all| all.iter().any(|s| s.as_str() == Some(scope)))
}

fn describe(capability: &Value) -> String {
    serde_json::from_value::<Capability>(capability.clone()).map_or_else(
        |_| field(capability, "/kind"),
        |c| c.key().replace('|', " "),
    )
}

fn risk_key(raw: &str) -> String {
    match raw {
        "contained" | "personal" | "files" | "critical" => raw.to_owned(),
        _ => "critical".to_owned(),
    }
}

fn outcome_key(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Allowed => "allowed",
        Outcome::Denied => "denied",
        Outcome::Asked => "asked",
        Outcome::Executed => "executed",
        Outcome::Failed => "failed_outcome",
    }
}

fn job_line(job: &Value) -> JobLine {
    let state = field(job, "/state");
    let reason = field(job, "/reason");
    let has_effects = job
        .get("has_effects")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let detail = if field(job, "/error_key").is_empty() {
        field(job, "/summary")
    } else {
        field(job, "/error_key")
    };
    JobLine {
        id: field(job, "/id"),
        title: field(job, "/title"),
        class: field(job, "/class"),
        needs_confirmation: state == "paused" && reason == "restart" && has_effects,
        terminal: matches!(
            state.as_str(),
            "succeeded" | "failed" | "cancelled" | "expired"
        ),
        state,
        reason,
        detail,
    }
}

impl Controller {
    pub fn consents(&mut self) -> SolarResult<Vec<ConsentLine>> {
        let result = self.call("consent.pending", &json!({}))?;
        let items = result
            .get("pending")
            .and_then(Value::as_array)
            .ok_or(SolarError::invalid("solar.error.shell.reply"))?;
        Ok(items
            .iter()
            .map(|p| ConsentLine {
                id: p.get("id").and_then(Value::as_u64).unwrap_or_default(),
                capability: p.get("capability").map_or_else(String::new, describe),
                risk: risk_key(&field(p, "/risk")),
                delay_ms: p
                    .get("confirm_delay_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or_default(),
                project_scope: scope_listed(p, "project"),
                session_scope: scope_listed(p, "session"),
            })
            .collect())
    }

    pub fn answer_consent(&mut self, id: u64, choice: ConsentChoice) -> SolarResult<()> {
        self.call(
            "consent.answer",
            &json!({"id": id, "answer": choice.wire()}),
        )
        .map(|_| ())
    }

    pub fn jobs(&mut self) -> SolarResult<Vec<JobLine>> {
        let result = self.call("job.list", &json!({}))?;
        let items = result
            .get("jobs")
            .and_then(Value::as_array)
            .ok_or(SolarError::invalid("solar.error.shell.reply"))?;
        Ok(items.iter().map(job_line).collect())
    }

    pub fn cancel_job(&mut self, job: &str) -> SolarResult<()> {
        self.call("job.cancel", &json!({"job": job})).map(|_| ())
    }

    pub fn resume_job(&mut self, job: &str, confirmed: bool) -> SolarResult<()> {
        self.call("job.resume", &json!({"job": job, "confirmed": confirmed}))
            .map(|_| ())
    }

    pub fn audit(&mut self) -> SolarResult<AuditView> {
        let (path, vault) = self
            .audit
            .as_ref()
            .ok_or(SolarError::not_found("solar.error.shell.audit_off"))?;
        let (entries, _) = read_file_entries(path, vault)?;
        let total = entries.len();
        let skip = total.saturating_sub(AUDIT_TAIL);
        let lines = entries
            .iter()
            .skip(skip)
            .rev()
            .map(|e| AuditLine {
                seq: e.seq,
                at_ms: e.at_ms,
                actor: e.actor.clone(),
                capability: e.capability.replace('|', " "),
                outcome: outcome_key(e.outcome).to_owned(),
            })
            .collect();
        Ok(AuditView {
            lines,
            total,
            verified: true,
        })
    }
}
