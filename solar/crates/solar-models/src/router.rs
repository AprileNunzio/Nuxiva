use solar_domain::{SolarError, SolarResult};

use crate::budget::Budget;
use crate::hardware::{ComputeUnit, HardwareProfile};
use crate::provider::{Locality, Provider, ProviderId, Registry, TaskClass};

#[derive(Debug, Clone, Copy)]
pub struct Request {
    pub class: TaskClass,
    pub private: bool,
    pub allow_remote: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    PrivateStaysLocal,
    LightRunsLocal,
    BestPriority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub provider: ProviderId,
    pub unit: Option<ComputeUnit>,
    pub reason: Reason,
}

fn unit_for(provider: &Provider, hw: HardwareProfile) -> Result<Option<ComputeUnit>, ()> {
    match provider.locality {
        Locality::Remote => Ok(None),
        Locality::Local => hw.best_unit(provider.needs_mb).map(Some).ok_or(()),
    }
}

pub fn route(
    registry: &Registry,
    request: Request,
    hw: HardwareProfile,
    budget: Budget,
) -> SolarResult<Decision> {
    let mut candidates: Vec<(&Provider, Option<ComputeUnit>)> = registry
        .all()
        .filter(|p| p.classes.contains(&request.class))
        .filter(|p| p.locality == Locality::Local || (request.allow_remote && !request.private))
        .filter(|p| budget.check(p.cost_per_call).is_ok())
        .filter_map(|p| unit_for(p, hw).ok().map(|u| (p, u)))
        .collect();
    candidates.sort_by(|a, b| {
        let local_a = a.0.locality == Locality::Local;
        let local_b = b.0.locality == Locality::Local;
        let prefer_local = request.private || request.class == TaskClass::Light;
        let by_local = if prefer_local {
            local_b.cmp(&local_a)
        } else {
            core::cmp::Ordering::Equal
        };
        by_local
            .then_with(|| b.0.priority.cmp(&a.0.priority))
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    let (provider, unit) = candidates
        .first()
        .copied()
        .ok_or_else(|| SolarError::not_found("solar.error.models.no_provider"))?;
    let reason = if request.private {
        Reason::PrivateStaysLocal
    } else if request.class == TaskClass::Light && provider.locality == Locality::Local {
        Reason::LightRunsLocal
    } else {
        Reason::BestPriority
    };
    Ok(Decision {
        provider: provider.id.clone(),
        unit,
        reason,
    })
}
