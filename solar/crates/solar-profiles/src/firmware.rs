use std::collections::BTreeSet;

use serde::Deserialize;
use solar_domain::{SolarError, SolarResult};

use crate::profile::Budget;

const MAX_MODULES: usize = 256;
const HEADROOM_PERCENT: u64 = 80;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleSpec {
    pub name: String,
    pub ram_kib: u32,
    pub flash_kib: u32,
    pub requires: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModuleFile {
    modules: Vec<ModuleSpec>,
}

#[derive(Debug, Clone)]
pub struct ModuleCatalog {
    modules: Vec<ModuleSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwarePlan {
    pub modules: Vec<String>,
    pub ram_kib: u32,
    pub flash_kib: u32,
    pub dual_partition: bool,
}

impl ModuleCatalog {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        let file: ModuleFile = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.profiles.modules"))?;
        if file.modules.len() > MAX_MODULES {
            return Err(SolarError::limit("solar.error.profiles.modules"));
        }
        Ok(Self {
            modules: file.modules,
        })
    }

    fn find(&self, name: &str) -> Option<&ModuleSpec> {
        self.modules.iter().find(|m| m.name == name)
    }

    fn resolve(
        &self,
        name: &str,
        chosen: &mut Vec<String>,
        seen: &mut BTreeSet<String>,
        depth: u8,
    ) -> SolarResult<()> {
        if depth > 8 {
            return Err(SolarError::limit("solar.error.profiles.module_depth"));
        }
        if !seen.insert(name.to_owned()) {
            return Ok(());
        }
        let module = self
            .find(name)
            .ok_or_else(|| SolarError::not_found("solar.error.profiles.module_unknown"))?;
        for dep in &module.requires {
            self.resolve(dep, chosen, seen, depth.saturating_add(1))?;
        }
        chosen.push(name.to_owned());
        Ok(())
    }

    pub fn plan(&self, budget: &Budget, wanted: &[&str]) -> SolarResult<FirmwarePlan> {
        let mut chosen = Vec::new();
        let mut seen = BTreeSet::new();
        for name in wanted {
            self.resolve(name, &mut chosen, &mut seen, 0)?;
        }
        let mut ram = 0u32;
        let mut flash = 0u32;
        for name in &chosen {
            if let Some(module) = self.find(name) {
                ram = ram.saturating_add(module.ram_kib);
                flash = flash.saturating_add(module.flash_kib);
            }
        }
        let ram_cap = u64::from(budget.ram_kib).saturating_mul(HEADROOM_PERCENT);
        if u64::from(ram).saturating_mul(100) > ram_cap {
            return Err(SolarError::limit("solar.error.profiles.ram_budget"));
        }
        let dual_flash = u64::from(flash).saturating_mul(2).saturating_mul(100);
        if dual_flash > u64::from(budget.flash_kib).saturating_mul(100) {
            return Err(SolarError::limit("solar.error.profiles.flash_budget"));
        }
        Ok(FirmwarePlan {
            modules: chosen,
            ram_kib: ram,
            flash_kib: flash,
            dual_partition: true,
        })
    }
}
