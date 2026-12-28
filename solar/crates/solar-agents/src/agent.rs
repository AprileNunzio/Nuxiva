use serde_json::to_string;
use solar_domain::{ErrorKind, SolarResult};

use crate::model::{Decision, ModelClient, ToolCall};
use crate::prompt::Prompt;

#[derive(Debug, Clone, Copy)]
pub struct Budget {
    pub max_iterations: u32,
    pub max_calls: u32,
    pub max_denials: u32,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_iterations: 24,
            max_calls: 16,
            max_denials: 3,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgentDef {
    pub name: String,
    pub instructions: String,
    pub allowed_tools: Vec<String>,
    pub budget: Budget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Done,
    Budget,
    Loop,
    Denials,
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub final_text: Option<String>,
    pub calls: Vec<ToolCall>,
    pub iterations: u32,
    pub stop: Stop,
}

pub trait ToolRunner: Send + Sync {
    fn invoke(&self, call: &ToolCall) -> SolarResult<String>;
}

const REPEAT_LIMIT: usize = 3;

pub fn run_agent(
    def: &AgentDef,
    goal: &str,
    model: &dyn ModelClient,
    tools: &dyn ToolRunner,
) -> SolarResult<RunResult> {
    let mut prompt = Prompt::default();
    prompt.push_system(&def.instructions);
    prompt.push_user(goal);
    let mut calls: Vec<ToolCall> = Vec::new();
    let mut denials = 0u32;
    let mut iterations = 0u32;
    let outcome = |final_text, calls, iterations, stop| RunResult {
        final_text,
        calls,
        iterations,
        stop,
    };
    while iterations < def.budget.max_iterations {
        iterations = iterations.saturating_add(1);
        match model.decide(&prompt)? {
            Decision::Final(text) => return Ok(outcome(Some(text), calls, iterations, Stop::Done)),
            Decision::Call(call) => {
                if u32::try_from(calls.len()).unwrap_or(u32::MAX) >= def.budget.max_calls {
                    return Ok(outcome(None, calls, iterations, Stop::Budget));
                }
                let key = to_string(&call).unwrap_or_default();
                let repeats = calls
                    .iter()
                    .rev()
                    .take(REPEAT_LIMIT - 1)
                    .filter(|c| to_string(c).unwrap_or_default() == key)
                    .count();
                calls.push(call.clone());
                if repeats >= REPEAT_LIMIT - 1 {
                    return Ok(outcome(None, calls, iterations, Stop::Loop));
                }
                if def.allowed_tools.contains(&call.name) {
                    match tools.invoke(&call) {
                        Ok(text) => prompt.push_tool(&text),
                        Err(e) if matches!(e.kind(), ErrorKind::Denied) => {
                            denials = denials.saturating_add(1);
                            prompt.push_tool(e.key());
                        }
                        Err(e) => prompt.push_tool(e.key()),
                    }
                } else {
                    denials = denials.saturating_add(1);
                    prompt.push_tool("solar.error.agent.tool_not_allowed");
                }
                if denials >= def.budget.max_denials {
                    return Ok(outcome(None, calls, iterations, Stop::Denials));
                }
            }
        }
    }
    Ok(outcome(None, calls, iterations, Stop::Budget))
}
