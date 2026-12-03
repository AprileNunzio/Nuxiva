use std::collections::BTreeSet;

use crate::config::{BPS, Config};
use crate::model::{Arrival, Incoming, Surface};

fn set(values: &[String]) -> BTreeSet<&str> {
    values
        .iter()
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .collect()
}

fn jaccard_bps(a: &BTreeSet<&str>, b: &BTreeSet<&str>) -> u32 {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let shared = a.intersection(b).count();
    let total = a.union(b).count();
    if total == 0 {
        return 0;
    }
    let scaled = shared
        .saturating_mul(10_000)
        .checked_div(total)
        .unwrap_or(0);
    u32::try_from(scaled).unwrap_or(BPS)
}

fn share(bps: u32, weight: u32) -> u32 {
    let scaled = u64::from(bps)
        .saturating_mul(u64::from(weight))
        .checked_div(u64::from(BPS));
    u32::try_from(scaled.unwrap_or(0)).unwrap_or(0)
}

fn same(a: Option<&str>, b: Option<&str>) -> bool {
    matches!((a, b), (Some(x), Some(y)) if !x.is_empty() && x == y)
}

fn freshness_bps(age_ms: u64, config: &Config) -> u32 {
    if age_ms <= config.fresh_ms {
        return BPS;
    }
    if age_ms >= config.stale_ms {
        return config.stale_floor_bps;
    }
    let span = config.stale_ms.saturating_sub(config.fresh_ms).max(1);
    let past = age_ms.saturating_sub(config.fresh_ms);
    let drop = u64::from(BPS.saturating_sub(config.stale_floor_bps))
        .saturating_mul(past)
        .checked_div(span)
        .unwrap_or(0);
    BPS.saturating_sub(u32::try_from(drop).unwrap_or(BPS))
}

#[must_use]
pub fn relatedness(
    surface: &Surface,
    entities: &[String],
    category: Option<&str>,
    config: &Config,
) -> u32 {
    let overlap = jaccard_bps(&set(&surface.entities), &set(entities));
    let mut score = share(overlap, config.entity_bps);
    if same(surface.category.as_deref(), category) {
        score = score.saturating_add(config.category_bps);
    }
    score.min(BPS)
}

#[must_use]
pub fn affinity(surface: &Surface, incoming: &Incoming, config: &Config) -> u32 {
    let direct = incoming
        .arrivals
        .iter()
        .map(|arrival| arrival_score(surface, arrival, config))
        .max()
        .unwrap_or(0);
    let contextual = relatedness(
        surface,
        &incoming.entities,
        incoming.category.as_deref(),
        config,
    );
    share(
        direct.max(contextual),
        freshness_bps(surface.age_ms, config),
    )
}

fn arrival_score(surface: &Surface, arrival: &Arrival, config: &Config) -> u32 {
    relatedness(
        surface,
        &arrival.entities,
        arrival.category.as_deref(),
        config,
    )
}

#[must_use]
pub fn same_widget(surface: &Surface, incoming: &Incoming) -> bool {
    incoming
        .arrivals
        .iter()
        .any(|arrival| !arrival.widget.is_empty() && arrival.widget == surface.widget)
}
