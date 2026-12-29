use serde::Deserialize;
use solar_domain::{SolarError, SolarResult};

use crate::capability::{Capability, CapabilitySet};
use crate::version::ContractVersion;

pub const MAX_MANIFEST_BYTES: usize = 16 * 1024;
pub const MAX_TOOLS: usize = 64;
const MAX_HOSTS: usize = 16;
const DIGEST_HEX: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PluginId(String);

impl PluginId {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        let valid = (3..=40).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !raw.starts_with('-')
            && !raw.ends_with('-');
        if valid {
            Ok(Self(raw.to_owned()))
        } else {
            Err(SolarError::invalid("solar.error.plugin.id"))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl PluginVersion {
    fn parse(raw: &str) -> SolarResult<Self> {
        let mut parts = raw.split('.').map(str::parse::<u16>);
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(Ok(major)), Some(Ok(minor)), Some(Ok(patch)), None) => Ok(Self {
                major,
                minor,
                patch,
            }),
            _ => Err(SolarError::invalid("solar.error.plugin.version")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginKind {
    Model,
    Bridge,
    Channel,
    Skill,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Isolation {
    Wasm,
    Process,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolDescriptor {
    pub name: String,
    pub description_key: String,
    pub requires: Capability,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTool {
    name: String,
    description_key: String,
    requires: Capability,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    id: String,
    name_key: String,
    version: String,
    contract: ContractVersion,
    kind: PluginKind,
    isolation: Isolation,
    digest: String,
    capabilities: Vec<Capability>,
    #[serde(default)]
    hosts: Vec<String>,
    tools: Vec<RawTool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: PluginId,
    pub name_key: String,
    pub version: PluginVersion,
    pub contract: ContractVersion,
    pub kind: PluginKind,
    pub isolation: Isolation,
    pub digest: String,
    pub capabilities: CapabilitySet,
    pub hosts: Vec<String>,
    pub tools: Vec<ToolDescriptor>,
}

fn i18n_key(raw: &str) -> bool {
    raw.len() <= 96
        && raw.contains('.')
        && !raw.starts_with('.')
        && !raw.ends_with('.')
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_'))
}

fn tool_name(raw: &str) -> bool {
    (1..=48).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn host(raw: &str) -> bool {
    (1..=253).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
        && !raw.starts_with(['.', '-'])
        && !raw.ends_with(['.', '-'])
}

impl PluginManifest {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(SolarError::limit("solar.error.plugin.manifest_size"));
        }
        let raw: RawManifest = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.plugin.manifest_format"))?;
        Self::validate(raw)
    }

    fn validate(raw: RawManifest) -> SolarResult<Self> {
        if !i18n_key(&raw.name_key) {
            return Err(SolarError::invalid("solar.error.plugin.name_key"));
        }
        let digest_ok = raw.digest.len() == DIGEST_HEX
            && raw
                .digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !digest_ok {
            return Err(SolarError::invalid("solar.error.plugin.digest"));
        }
        if raw.tools.is_empty() || raw.tools.len() > MAX_TOOLS {
            return Err(SolarError::limit("solar.error.plugin.tools"));
        }
        let capabilities: CapabilitySet = raw.capabilities.iter().copied().collect();
        let network = capabilities.contains(Capability::Network);
        if network == raw.hosts.is_empty() || raw.hosts.len() > MAX_HOSTS {
            return Err(SolarError::invalid("solar.error.plugin.hosts"));
        }
        if !raw.hosts.iter().all(|h| host(h)) {
            return Err(SolarError::invalid("solar.error.plugin.host_format"));
        }
        let mut tools: Vec<ToolDescriptor> = Vec::with_capacity(raw.tools.len());
        for tool in raw.tools {
            let unique = !tools.iter().any(|known| known.name == tool.name);
            let declared = CapabilitySet::empty()
                .with(tool.requires)
                .is_subset_of(capabilities);
            if !tool_name(&tool.name) || !i18n_key(&tool.description_key) || !unique || !declared {
                return Err(SolarError::invalid("solar.error.plugin.tool"));
            }
            tools.push(ToolDescriptor {
                name: tool.name,
                description_key: tool.description_key,
                requires: tool.requires,
            });
        }
        Ok(Self {
            id: PluginId::parse(&raw.id)?,
            name_key: raw.name_key,
            version: PluginVersion::parse(&raw.version)?,
            contract: raw.contract,
            kind: raw.kind,
            isolation: raw.isolation,
            digest: raw.digest,
            capabilities,
            hosts: raw.hosts,
            tools,
        })
    }

    #[must_use]
    pub fn tool(&self, name: &str) -> Option<&ToolDescriptor> {
        self.tools.iter().find(|tool| tool.name == name)
    }
}
