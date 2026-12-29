use ed25519_dalek::SigningKey;
use solar_domain::{Entropy, SolarResult};
use solar_node::{
    AdapterRef, Channel, FirmwareInfo, ManifestBody, ModelInfo, NodeId, NodeManifest, Power,
    Resources, Role, SemVer, hex,
};

pub fn manifest(entropy: &dyn Entropy) -> SolarResult<(NodeId, NodeManifest)> {
    let mut seed = [0u8; 32];
    entropy.fill(&mut seed)?;
    let key = SigningKey::from_bytes(&seed);
    let public = key.verifying_key();
    let id = NodeId::from_public_key(public.as_bytes());
    let cores =
        std::thread::available_parallelism().map_or(1, |n| u32::try_from(n.get()).unwrap_or(1));
    let body = ManifestBody {
        schema: solar_node::MANIFEST_SCHEMA.to_owned(),
        node_id: id,
        public_key: hex::encode(public.as_bytes()),
        device_class: "console-host".to_owned(),
        model: ModelInfo {
            vendor: "nuxiva".to_owned(),
            name: std::env::consts::OS.to_owned(),
        },
        firmware: FirmwareInfo {
            version: SemVer::new(0, 1, 0),
            channel: Channel::Beta,
            image_hash: hex::encode(blake3::hash(&seed).as_bytes()),
        },
        resources: Resources {
            cpu_cores: cores,
            cpu_mhz: 0,
            ram_kib: 0,
            flash_kib: 0,
            disk_mib: 0,
            power: Power::Mains,
        },
        capabilities: Vec::new(),
        roles: vec![Role::Coordinator, Role::Interface],
        locale: vec![
            "it".to_owned(),
            "en".to_owned(),
            "fr".to_owned(),
            "es".to_owned(),
        ],
        adapter: AdapterRef {
            id: "solar-serve".to_owned(),
            version: SemVer::new(0, 1, 0),
        },
        profile_ref: None,
    };
    Ok((id, body.sign(&key)?))
}
