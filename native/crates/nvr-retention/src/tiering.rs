use std::collections::BTreeSet;

use nuxiva_nvr_core::{Segment, Tier};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TierPolicy {
    pub downgrade_after_ms: u64,
    pub cold_after_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierPlan {
    pub downgrade: Vec<(String, String)>,
    pub to_cold: Vec<(String, String)>,
}

#[must_use]
pub fn plan_tiers(
    segments: &[Segment],
    already_downgraded: &BTreeSet<String>,
    policy: &TierPolicy,
    now_ms: u64,
) -> TierPlan {
    let mut plan = TierPlan::default();
    for s in segments {
        if s.tier == Tier::Pinned || !s.video {
            continue;
        }
        let age = now_ms.saturating_sub(s.end_ms());
        let key = (s.camera.clone(), s.id.clone());
        if age > policy.cold_after_ms {
            plan.to_cold.push(key);
        } else if age > policy.downgrade_after_ms && !already_downgraded.contains(&s.id) {
            plan.downgrade.push(key);
        }
    }
    plan
}
