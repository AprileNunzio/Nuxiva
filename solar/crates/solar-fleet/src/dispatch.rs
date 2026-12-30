use solar_domain::{SolarError, SolarResult};
use solar_sync::{DeviceId, DeviceRegistry};

const MAX_TARGETS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub device: DeviceId,
    pub tags: Vec<String>,
    pub online: bool,
    pub load: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Dispatcher {
    targets: Vec<Target>,
}

impl Dispatcher {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    pub fn register(&mut self, target: Target) -> SolarResult<()> {
        if self.targets.len() >= MAX_TARGETS {
            return Err(SolarError::limit("solar.error.fleet.too_many_targets"));
        }
        self.targets.retain(|t| t.device != target.device);
        self.targets.push(target);
        Ok(())
    }

    pub fn pick(&self, tag: &str, registry: &DeviceRegistry) -> SolarResult<&DeviceId> {
        self.targets
            .iter()
            .filter(|t| {
                t.online && registry.is_trusted(&t.device) && t.tags.iter().any(|x| x == tag)
            })
            .min_by(|a, b| a.load.cmp(&b.load).then_with(|| a.device.cmp(&b.device)))
            .map(|t| &t.device)
            .ok_or_else(|| SolarError::not_found("solar.error.fleet.no_target"))
    }
}
