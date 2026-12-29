use std::collections::BTreeSet;

use ed25519_dalek::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use solar_domain::{SolarError, SolarResult};

use crate::capability::{Catalog, DeclaredCapability, Risk};
use crate::hex;
use crate::ids::{NodeId, SemVer};
use crate::signing;

const DOMAIN: &str = "nuxiva.manifest.v1";

pub const MANIFEST_SCHEMA: &str = "manifest/1";
pub const MAX_MANIFEST_BYTES: usize = 32 * 1024;
pub const MAX_CAPABILITIES: usize = 64;
const MAX_TEXT: usize = 64;
const MAX_LOCALES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Sensor,
    Interface,
    Compute,
    Memory,
    Coordinator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Beta,
    Stable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Power {
    Mains,
    Battery,
    Poe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub vendor: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareInfo {
    pub version: SemVer,
    pub channel: Channel,
    pub image_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resources {
    pub cpu_cores: u32,
    pub cpu_mhz: u32,
    pub ram_kib: u64,
    pub flash_kib: u64,
    pub disk_mib: u64,
    pub power: Power,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterRef {
    pub id: String,
    pub version: SemVer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestBody {
    pub schema: String,
    pub node_id: NodeId,
    pub public_key: String,
    pub device_class: String,
    pub model: ModelInfo,
    pub firmware: FirmwareInfo,
    pub resources: Resources,
    pub capabilities: Vec<DeclaredCapability>,
    pub roles: Vec<Role>,
    pub locale: Vec<String>,
    pub adapter: AdapterRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeManifest {
    pub body: ManifestBody,
    pub signature: [u8; 64],
    pub ignored_fields: Vec<String>,
}

fn text_ok(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_TEXT && !text.chars().any(char::is_control)
}

impl ManifestBody {
    pub fn signing_bytes(&self) -> SolarResult<Vec<u8>> {
        serde_json::to_vec(self)
            .map_err(|_| SolarError::invalid("solar.error.node.manifest_encode"))
    }

    pub fn sign(self, key: &SigningKey) -> SolarResult<NodeManifest> {
        let signature = signing::sign(DOMAIN, key, &self.signing_bytes()?);
        Ok(NodeManifest {
            body: self,
            signature,
            ignored_fields: Vec::new(),
        })
    }

    pub fn verifying_key(&self) -> SolarResult<VerifyingKey> {
        let raw = hex::decode_array::<32>(&self.public_key)?;
        VerifyingKey::from_bytes(&raw)
            .map_err(|_| SolarError::crypto("solar.error.node.public_key"))
    }

    fn validate_shape(&self) -> SolarResult<()> {
        if self.schema != MANIFEST_SCHEMA {
            return Err(SolarError::invalid("solar.error.node.manifest_schema"));
        }
        let key = self.verifying_key()?;
        if !self.node_id.matches_key(&key) {
            return Err(SolarError::integrity("solar.error.node.id_mismatch"));
        }
        hex::decode_array::<32>(&self.firmware.image_hash)?;
        let texts = [
            &self.device_class,
            &self.model.vendor,
            &self.model.name,
            &self.adapter.id,
        ];
        if !texts.iter().all(|t| text_ok(t)) {
            return Err(SolarError::invalid("solar.error.node.text"));
        }
        if self.capabilities.len() > MAX_CAPABILITIES {
            return Err(SolarError::limit("solar.error.node.too_many_capabilities"));
        }
        if self.locale.len() > MAX_LOCALES || !self.locale.iter().all(|l| text_ok(l)) {
            return Err(SolarError::invalid("solar.error.node.locale"));
        }
        let unique: BTreeSet<_> = self.capabilities.iter().map(|c| &c.id).collect();
        if unique.len() != self.capabilities.len() {
            return Err(SolarError::conflict(
                "solar.error.node.capability_duplicate",
            ));
        }
        if self.roles.is_empty() {
            return Err(SolarError::invalid("solar.error.node.roles"));
        }
        Ok(())
    }
}

impl NodeManifest {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(SolarError::limit("solar.error.node.manifest_size"));
        }
        let mut object: Map<String, Value> = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.node.manifest_format"))?;
        let Some(Value::String(signature_hex)) = object.remove("signature") else {
            return Err(SolarError::invalid("solar.error.node.signature_missing"));
        };
        let signature = hex::decode_array::<64>(&signature_hex)?;
        let ignored_fields: Vec<String> = object
            .keys()
            .filter(|k| !KNOWN_KEYS.contains(&k.as_str()))
            .cloned()
            .collect();
        for key in &ignored_fields {
            object.remove(key);
        }
        let body: ManifestBody = serde_json::from_value(Value::Object(object))
            .map_err(|_| SolarError::invalid("solar.error.node.manifest_fields"))?;
        body.validate_shape()?;
        Ok(Self {
            body,
            signature,
            ignored_fields,
        })
    }

    pub fn verify_signature(&self) -> SolarResult<()> {
        let key = self.body.verifying_key()?;
        signing::verify(DOMAIN, &key, &self.body.signing_bytes()?, &self.signature)
    }

    pub fn to_json(&self) -> SolarResult<Vec<u8>> {
        let mut value = serde_json::to_value(&self.body)
            .map_err(|_| SolarError::invalid("solar.error.node.manifest_encode"))?;
        if let Value::Object(map) = &mut value {
            map.insert(
                "signature".to_owned(),
                Value::String(hex::encode(&self.signature)),
            );
        }
        serde_json::to_vec(&value)
            .map_err(|_| SolarError::invalid("solar.error.node.manifest_encode"))
    }

    pub fn validate_capabilities(&self, catalog: &Catalog) -> SolarResult<CapabilityReport> {
        let mut accepted = Vec::new();
        let mut unknown = Vec::new();
        for declared in &self.body.capabilities {
            match catalog.get(&declared.id) {
                None => unknown.push(declared.id.clone()),
                Some(entry) => {
                    catalog.validate(declared)?;
                    accepted.push((declared.id.clone(), entry.risk));
                }
            }
        }
        Ok(CapabilityReport { accepted, unknown })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityReport {
    pub accepted: Vec<(crate::capability::CapabilityId, Risk)>,
    pub unknown: Vec<crate::capability::CapabilityId>,
}

impl CapabilityReport {
    #[must_use]
    pub fn sensitive(&self) -> Vec<&crate::capability::CapabilityId> {
        self.accepted
            .iter()
            .filter(|(_, risk)| *risk == Risk::Sensitive)
            .map(|(id, _)| id)
            .collect()
    }
}

const KNOWN_KEYS: [&str; 12] = [
    "schema",
    "node_id",
    "public_key",
    "device_class",
    "model",
    "firmware",
    "resources",
    "capabilities",
    "roles",
    "locale",
    "adapter",
    "profile_ref",
];
