use std::collections::BTreeSet;

const DAY_MS: u64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    pub daily: u32,
    pub weekly: u32,
    pub monthly: u32,
}

impl Retention {
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            daily: 7,
            weekly: 4,
            monthly: 6,
        }
    }
}

fn newest_per_bucket(sorted_desc: &[u64], bucket_days: u64, count: u32) -> BTreeSet<u64> {
    let mut seen = BTreeSet::new();
    let mut keep = BTreeSet::new();
    for &ts in sorted_desc {
        let bucket = ts
            .checked_div(DAY_MS)
            .and_then(|d| d.checked_div(bucket_days))
            .unwrap_or(0);
        if seen.len() >= usize::try_from(count).unwrap_or(0) && !seen.contains(&bucket) {
            break;
        }
        if seen.insert(bucket) {
            keep.insert(ts);
        }
    }
    keep
}

#[must_use]
pub fn select_keep(backups: &[u64], policy: Retention) -> BTreeSet<u64> {
    let mut sorted: Vec<u64> = backups.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted.dedup();
    let mut keep = newest_per_bucket(&sorted, 1, policy.daily);
    keep.extend(newest_per_bucket(&sorted, 7, policy.weekly));
    keep.extend(newest_per_bucket(&sorted, 30, policy.monthly));
    keep
}
