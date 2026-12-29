use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::task::{DataClass, TaskKind};

pub const POLICY_SCHEMA: &str = "routing-policy/1";
const MAX_POLICY_BYTES: usize = 16 * 1024;
const MAX_RULES: usize = 64;
const MAX_WEIGHT: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weights {
    pub capability: u32,
    pub load: u32,
    pub proximity: u32,
    pub latency: u32,
    pub energy: u32,
    pub reliability: u32,
    pub thermal: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    LocalOnly,
    PreferMains,
    PreferNearest,
    DenyRemote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name_key: String,
    #[serde(default)]
    pub data: Option<DataClass>,
    #[serde(default)]
    pub kind: Option<TaskKind>,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutingPolicy {
    pub schema: String,
    pub revision: u32,
    pub weights: Weights,
    pub rules: Vec<Rule>,
}

impl RoutingPolicy {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_POLICY_BYTES {
            return Err(SolarError::limit("solar.error.node.policy_size"));
        }
        let policy: Self = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.node.policy_format"))?;
        let w = &policy.weights;
        let weights = [
            w.capability,
            w.load,
            w.proximity,
            w.latency,
            w.energy,
            w.reliability,
            w.thermal,
        ];
        if policy.schema != POLICY_SCHEMA
            || policy.rules.len() > MAX_RULES
            || weights.iter().any(|v| *v > MAX_WEIGHT)
            || weights.iter().all(|v| *v == 0)
        {
            return Err(SolarError::invalid("solar.error.node.policy_fields"));
        }
        Ok(policy)
    }

    #[must_use]
    pub fn actions_for(&self, data: DataClass, kind: TaskKind) -> Vec<Action> {
        self.rules
            .iter()
            .filter(|rule| {
                rule.data.is_none_or(|d| d == data) && rule.kind.is_none_or(|k| k == kind)
            })
            .map(|rule| rule.action)
            .collect()
    }

    #[must_use]
    pub fn default_policy() -> Self {
        Self {
            schema: POLICY_SCHEMA.to_owned(),
            revision: 1,
            weights: Weights {
                capability: 40,
                load: 15,
                proximity: 10,
                latency: 10,
                energy: 8,
                reliability: 12,
                thermal: 5,
            },
            rules: vec![
                Rule {
                    name_key: "solar.policy.minor_local".to_owned(),
                    data: Some(DataClass::Minor),
                    kind: None,
                    action: Action::LocalOnly,
                },
                Rule {
                    name_key: "solar.policy.confidential_local".to_owned(),
                    data: Some(DataClass::Confidential),
                    kind: None,
                    action: Action::LocalOnly,
                },
                Rule {
                    name_key: "solar.policy.speech_nearest".to_owned(),
                    data: None,
                    kind: Some(TaskKind::Synthesis),
                    action: Action::PreferNearest,
                },
                Rule {
                    name_key: "solar.policy.indexing_mains".to_owned(),
                    data: None,
                    kind: Some(TaskKind::Indexing),
                    action: Action::PreferMains,
                },
            ],
        }
    }
}
