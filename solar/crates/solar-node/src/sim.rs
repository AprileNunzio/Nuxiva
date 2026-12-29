use std::collections::BTreeMap;

use ed25519_dalek::SigningKey;
use solar_domain::SolarResult;

use crate::capability::{CapabilityId, DeclaredCapability, ParamValue, Trust};
use crate::ids::{NodeId, SemVer};
use crate::manifest::{
    AdapterRef, Channel, FirmwareInfo, ManifestBody, ModelInfo, NodeManifest, Power, Resources,
    Role,
};

#[derive(Debug, Clone)]
pub struct SimSpec {
    pub seed: [u8; 32],
    pub device_class: String,
    pub cpu_cores: u32,
    pub ram_kib: u64,
    pub power: Power,
    pub roles: Vec<Role>,
    pub capabilities: Vec<(String, Vec<(String, ParamValue)>)>,
}

#[derive(Debug, Clone)]
pub struct SimNode {
    pub key: SigningKey,
    pub manifest: NodeManifest,
}

impl SimNode {
    pub fn build(spec: &SimSpec) -> SolarResult<Self> {
        let key = SigningKey::from_bytes(&spec.seed);
        let public = key.verifying_key();
        let mut capabilities = Vec::new();
        for (id, params) in &spec.capabilities {
            capabilities.push(DeclaredCapability {
                id: CapabilityId::parse(id)?,
                params: params.iter().cloned().collect::<BTreeMap<_, _>>(),
                trust: Trust::Declared,
            });
        }
        let body = ManifestBody {
            schema: crate::manifest::MANIFEST_SCHEMA.to_owned(),
            node_id: NodeId::from_public_key(public.as_bytes()),
            public_key: crate::hex::encode(public.as_bytes()),
            device_class: spec.device_class.clone(),
            model: ModelInfo {
                vendor: "sim".to_owned(),
                name: "simulated".to_owned(),
            },
            firmware: FirmwareInfo {
                version: SemVer::new(1, 0, 0),
                channel: Channel::Beta,
                image_hash: crate::hex::encode(blake3::hash(&spec.seed).as_bytes()),
            },
            resources: Resources {
                cpu_cores: spec.cpu_cores,
                cpu_mhz: 1000,
                ram_kib: spec.ram_kib,
                flash_kib: 4096,
                disk_mib: 0,
                power: spec.power,
            },
            capabilities,
            roles: spec.roles.clone(),
            locale: vec!["it".to_owned(), "en".to_owned()],
            adapter: AdapterRef {
                id: "sim".to_owned(),
                version: SemVer::new(1, 0, 0),
            },
            profile_ref: None,
        };
        let manifest = body.sign(&key)?;
        Ok(Self { key, manifest })
    }

    #[must_use]
    pub fn id(&self) -> NodeId {
        self.manifest.body.node_id
    }
}
