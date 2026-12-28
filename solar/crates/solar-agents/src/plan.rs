use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::model::ToolCall;

pub const MAX_STEPS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub deps: Vec<String>,
    pub call: ToolCall,
    pub expect_contains: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub steps: Vec<Step>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

impl Plan {
    pub fn order(&self) -> SolarResult<Vec<usize>> {
        if self.steps.is_empty() || self.steps.len() > MAX_STEPS {
            return Err(SolarError::limit("solar.error.plan.size"));
        }
        let mut index: HashMap<&str, usize> = HashMap::new();
        for (i, step) in self.steps.iter().enumerate() {
            if !valid_id(&step.id) || index.insert(step.id.as_str(), i).is_some() {
                return Err(SolarError::invalid("solar.error.plan.id"));
            }
        }
        for step in &self.steps {
            if step.deps.len() > MAX_STEPS
                || step
                    .deps
                    .iter()
                    .any(|d| !index.contains_key(d.as_str()) || *d == step.id)
            {
                return Err(SolarError::invalid("solar.error.plan.dep"));
            }
        }
        let mut done: HashSet<&str> = HashSet::new();
        let mut order = Vec::new();
        while order.len() < self.steps.len() {
            let before = order.len();
            for (i, step) in self.steps.iter().enumerate() {
                if !done.contains(step.id.as_str())
                    && step.deps.iter().all(|d| done.contains(d.as_str()))
                {
                    done.insert(step.id.as_str());
                    order.push(i);
                }
            }
            if order.len() == before {
                return Err(SolarError::invalid("solar.error.plan.cycle"));
            }
        }
        Ok(order)
    }
}
