use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::value::Value;

pub const MAX_TEXT_CHARS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Machine,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Low,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    Bool,
    Int { min: i64, max: i64 },
    Choice { options: Vec<String> },
    Text { max_chars: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingDef {
    pub id: String,
    pub kind: Kind,
    pub default: Value,
    pub scope: Scope,
    pub risk: Risk,
    pub capability: Option<String>,
}

fn id_valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && !id.starts_with('.')
        && !id.ends_with('.')
        && !id.contains("..")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_'))
}

impl SettingDef {
    pub fn check(&self, value: &Value) -> SolarResult<()> {
        let ok = match (&self.kind, value) {
            (Kind::Bool, Value::Bool(_)) => true,
            (Kind::Int { min, max }, Value::Int(n)) => n >= min && n <= max,
            (Kind::Choice { options }, Value::Text(t)) => options.iter().any(|o| o == t),
            (Kind::Text { max_chars }, Value::Text(t)) => {
                t.chars().count() <= (*max_chars).min(MAX_TEXT_CHARS)
                    && !t.chars().any(char::is_control)
            }
            _ => false,
        };
        if ok {
            Ok(())
        } else {
            Err(SolarError::invalid("solar.error.settings.value"))
        }
    }

    pub fn validate(&self) -> SolarResult<()> {
        if !id_valid(&self.id) {
            return Err(SolarError::invalid("solar.error.settings.id"));
        }
        if let Kind::Int { min, max } = &self.kind {
            if min > max {
                return Err(SolarError::invalid("solar.error.settings.range"));
            }
        }
        if let Kind::Choice { options } = &self.kind {
            if options.is_empty() {
                return Err(SolarError::invalid("solar.error.settings.options"));
            }
        }
        self.check(&self.default)
    }
}
