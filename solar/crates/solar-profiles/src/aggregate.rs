use std::collections::{BTreeMap, BTreeSet};

use solar_domain::{SolarError, SolarResult};

use crate::profile::Maturity;
use crate::report::Report;

const MAX_REPORTS_PER_PROFILE: usize = 4096;

#[derive(Debug, Clone, Copy)]
pub struct Thresholds {
    pub confirmed_clusters: usize,
    pub confirmed_variants: usize,
    pub stable_firmwares: usize,
    pub stable_span_ms: u64,
    pub min_interval_ms: u64,
}

impl Thresholds {
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            confirmed_clusters: 3,
            confirmed_variants: 2,
            stable_firmwares: 3,
            stable_span_ms: 30 * 24 * 60 * 60 * 1000,
            min_interval_ms: 24 * 60 * 60 * 1000,
        }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    report: Report,
    at_ms: u64,
}

#[derive(Debug, Default)]
pub struct Aggregator {
    by_profile: BTreeMap<String, Vec<Entry>>,
    last_seen: BTreeMap<[u8; 16], u64>,
}

impl Aggregator {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn submit(
        &mut self,
        report: Report,
        now_ms: u64,
        thresholds: Thresholds,
    ) -> SolarResult<()> {
        report.verify()?;
        let id = report.install_id();
        if let Some(last) = self.last_seen.get(&id) {
            if now_ms.saturating_sub(*last) < thresholds.min_interval_ms {
                return Err(SolarError::limit("solar.error.profiles.rate"));
            }
        }
        let entries = self
            .by_profile
            .entry(report.draft.profile_id.clone())
            .or_default();
        if entries.len() >= MAX_REPORTS_PER_PROFILE {
            return Err(SolarError::limit("solar.error.profiles.full"));
        }
        self.last_seen.insert(id, now_ms);
        entries.push(Entry {
            report,
            at_ms: now_ms,
        });
        Ok(())
    }

    #[must_use]
    pub fn maturity(&self, profile_id: &str, now_ms: u64, thresholds: Thresholds) -> Maturity {
        let Some(entries) = self.by_profile.get(profile_id) else {
            return Maturity::Draft;
        };
        let passing: Vec<&Entry> = entries
            .iter()
            .filter(|e| e.report.draft.suite_passed)
            .collect();
        let failing = entries.len().saturating_sub(passing.len());
        if passing.is_empty() {
            return Maturity::Draft;
        }
        if failing > passing.len() {
            return Maturity::Deprecated;
        }
        let security = entries
            .iter()
            .any(|e| e.report.draft.problems.iter().any(|p| p.starts_with("SEC")));
        if security {
            return Maturity::Verified;
        }
        let clusters: BTreeSet<[u8; 32]> = passing.iter().map(|e| e.report.cluster()).collect();
        let installs: BTreeSet<[u8; 16]> = passing.iter().map(|e| e.report.install_id()).collect();
        let variants: BTreeSet<(&str, &str)> = passing
            .iter()
            .map(|e| {
                (
                    e.report.draft.model.as_str(),
                    e.report.draft.vendor.as_str(),
                )
            })
            .collect();
        let firmwares: BTreeSet<_> = passing.iter().map(|e| e.report.draft.firmware).collect();
        let independent = clusters.len().min(installs.len());
        let confirmed = independent >= thresholds.confirmed_clusters
            && (variants.len() >= thresholds.confirmed_variants
                || firmwares.len() >= thresholds.confirmed_variants);
        if !confirmed {
            return Maturity::Verified;
        }
        let first = passing.iter().map(|e| e.at_ms).min().unwrap_or(now_ms);
        let last_fail = entries
            .iter()
            .filter(|e| !e.report.draft.suite_passed)
            .map(|e| e.at_ms)
            .max();
        let regression =
            last_fail.is_some_and(|t| now_ms.saturating_sub(t) < thresholds.stable_span_ms);
        let span_ok = now_ms.saturating_sub(first) >= thresholds.stable_span_ms;
        if firmwares.len() >= thresholds.stable_firmwares && span_ok && !regression {
            Maturity::Stable
        } else {
            Maturity::Confirmed
        }
    }
}
