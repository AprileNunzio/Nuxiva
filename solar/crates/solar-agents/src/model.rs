use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use solar_domain::{SolarError, SolarResult};

use crate::prompt::Prompt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolCall {
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Call(ToolCall),
    Final(String),
}

pub trait ModelClient: Send + Sync {
    fn decide(&self, prompt: &Prompt) -> SolarResult<Decision>;
}

#[derive(Debug)]
pub struct FakeModel {
    script: Mutex<Vec<Decision>>,
    pub prompts: Mutex<Vec<String>>,
}

impl FakeModel {
    #[must_use]
    pub fn new(mut script: Vec<Decision>) -> Self {
        script.reverse();
        Self {
            script: Mutex::new(script),
            prompts: Mutex::new(Vec::new()),
        }
    }
}

impl ModelClient for FakeModel {
    fn decide(&self, prompt: &Prompt) -> SolarResult<Decision> {
        self.prompts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(prompt.render());
        self.script
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop()
            .ok_or(SolarError::not_found("solar.error.agent.script_end"))
    }
}
