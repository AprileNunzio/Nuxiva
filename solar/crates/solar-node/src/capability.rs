use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

const MAX_CATALOG_BYTES: usize = 128 * 1024;
const MAX_ID_LEN: usize = 48;
const MAX_TEXT_PARAM: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct CapabilityId(String);

impl CapabilityId {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        let valid = !raw.is_empty()
            && raw.len() <= MAX_ID_LEN
            && raw.split('.').all(|segment| {
                !segment.is_empty()
                    && segment
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            });
        if valid {
            Ok(Self(raw.to_owned()))
        } else {
            Err(SolarError::invalid("solar.error.node.capability_id"))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn family(&self) -> &str {
        self.0.split('.').next().unwrap_or_default()
    }
}

impl<'de> Deserialize<'de> for CapabilityId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(|e| serde::de::Error::custom(e.key()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Low,
    Medium,
    Sensitive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    Declared,
    Measured,
    Certified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    Bool(bool),
    Int(i64),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ParamKind {
    Int,
    Bool,
    Text,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ParamSpec {
    name: String,
    kind: ParamKind,
    #[serde(default)]
    min: Option<i64>,
    #[serde(default)]
    max: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEntry {
    pub id: CapabilityId,
    pub risk: Risk,
    pub permission: String,
    params: Vec<ParamSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogFile {
    schema: String,
    entries: Vec<CatalogEntry>,
}

#[derive(Debug, Clone)]
pub struct Catalog {
    entries: BTreeMap<CapabilityId, CatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclaredCapability {
    pub id: CapabilityId,
    #[serde(default)]
    pub params: BTreeMap<String, ParamValue>,
    #[serde(default = "default_trust")]
    pub trust: Trust,
}

const fn default_trust() -> Trust {
    Trust::Declared
}

impl Catalog {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_CATALOG_BYTES {
            return Err(SolarError::limit("solar.error.node.catalog_size"));
        }
        let file: CatalogFile = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.node.catalog_format"))?;
        if file.schema != "capability-catalog/1" {
            return Err(SolarError::invalid("solar.error.node.catalog_schema"));
        }
        let mut entries = BTreeMap::new();
        for entry in file.entries {
            if entries.insert(entry.id.clone(), entry).is_some() {
                return Err(SolarError::conflict("solar.error.node.catalog_duplicate"));
            }
        }
        Ok(Self { entries })
    }

    pub fn builtin() -> SolarResult<Self> {
        Self::parse(include_bytes!("../data/catalog.json"))
    }

    #[must_use]
    pub fn get(&self, id: &CapabilityId) -> Option<&CatalogEntry> {
        self.entries.get(id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn ids(&self) -> impl Iterator<Item = &CapabilityId> {
        self.entries.keys()
    }

    pub fn validate(&self, declared: &DeclaredCapability) -> SolarResult<&CatalogEntry> {
        let entry = self
            .entries
            .get(&declared.id)
            .ok_or_else(|| SolarError::not_found("solar.error.node.capability_unknown"))?;
        for (name, value) in &declared.params {
            let spec = entry
                .params
                .iter()
                .find(|spec| &spec.name == name)
                .ok_or_else(|| SolarError::invalid("solar.error.node.param_unknown"))?;
            check_value(spec, value)?;
        }
        Ok(entry)
    }
}

fn check_value(spec: &ParamSpec, value: &ParamValue) -> SolarResult<()> {
    match (spec.kind, value) {
        (ParamKind::Bool, ParamValue::Bool(_)) => Ok(()),
        (ParamKind::Int, ParamValue::Int(n)) => {
            let low = spec.min.is_none_or(|min| *n >= min);
            let high = spec.max.is_none_or(|max| *n <= max);
            if low && high {
                Ok(())
            } else {
                Err(SolarError::invalid("solar.error.node.param_range"))
            }
        }
        (ParamKind::Text, ParamValue::Text(text)) if text.len() <= MAX_TEXT_PARAM => Ok(()),
        _ => Err(SolarError::invalid("solar.error.node.param_type")),
    }
}
