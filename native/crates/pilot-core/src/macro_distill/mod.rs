use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{PilotError, PilotResult};
use crate::guard::is_sensitive_app;
use crate::sanitizer::sanitize_input;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroStep {
    pub app_identifier: String,
    pub node_id: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistilledMacro {
    pub macro_id: String,
    pub trigger_phrase: String,
    pub steps: Vec<MacroStep>,
    pub confirmations: u32,
    pub promoted: bool,
}

#[derive(Debug, Default)]
pub struct MacroDistiller {
    macros: Vec<DistilledMacro>,
    promotion_threshold: u32,
}

impl MacroDistiller {
    #[must_use]
    pub fn new(promotion_threshold: u32) -> Self {
        Self {
            macros: Vec::new(),
            promotion_threshold: promotion_threshold.max(1),
        }
    }

    pub fn record_confirmed(
        &mut self,
        trigger_phrase: &str,
        steps: Vec<MacroStep>,
    ) -> PilotResult<DistilledMacro> {
        let clean_phrase = sanitize_input(trigger_phrase)?.to_ascii_lowercase();
        if steps.is_empty() {
            return Err(PilotError::InvalidInput(String::from("empty_macro_steps")));
        }
        for step in &steps {
            if is_sensitive_app(&step.app_identifier, "") {
                return Err(PilotError::PolicyDenied(String::from(
                    "sensitive_app_in_macro",
                )));
            }
        }

        let id = compute_macro_id(&clean_phrase, &steps);
        if let Some(existing) = self.macros.iter_mut().find(|m| m.macro_id == id) {
            existing.confirmations = existing.confirmations.saturating_add(1);
            if existing.confirmations >= self.promotion_threshold {
                existing.promoted = true;
            }
            return Ok(existing.clone());
        }

        let created = DistilledMacro {
            macro_id: id,
            trigger_phrase: clean_phrase,
            steps,
            confirmations: 1,
            promoted: self.promotion_threshold == 1,
        };
        self.macros.push(created.clone());
        Ok(created)
    }

    #[must_use]
    pub fn match_promoted(&self, phrase: &str) -> Option<&DistilledMacro> {
        let clean = phrase.trim().to_ascii_lowercase();
        self.macros
            .iter()
            .find(|m| m.promoted && m.trigger_phrase == clean)
    }
}

fn compute_macro_id(phrase: &str, steps: &[MacroStep]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(phrase.as_bytes());
    for step in steps {
        hasher.update(b"|");
        hasher.update(step.app_identifier.as_bytes());
        hasher.update(b":");
        hasher.update(step.node_id.as_bytes());
        hasher.update(b":");
        hasher.update(step.action.as_bytes());
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(16);
    for byte in digest.iter().take(8) {
        use core::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}
