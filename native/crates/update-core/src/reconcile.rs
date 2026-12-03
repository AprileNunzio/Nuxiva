use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX_PARTS: usize = 4;
pub const MAX_FAILURES: u32 = 5;
pub const STABLE_SECONDS: f64 = 600.0;
pub const BASE_BACKOFF: f64 = 300.0;
pub const MAX_BACKOFF: f64 = 21_600.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u64; MAX_PARTS]);

impl Version {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let text = raw.trim().strip_prefix('v').unwrap_or_else(|| raw.trim());
        if text.is_empty() || text.len() > 40 {
            return None;
        }
        let mut parts = [0_u64; MAX_PARTS];
        let mut pieces = text.split('.');
        for slot in &mut parts {
            let Some(piece) = pieces.next() else { break };
            if piece.is_empty() || piece.len() > 9 || !piece.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *slot = piece.parse().ok()?;
        }
        if pieces.next().is_some() {
            return None;
        }
        Some(Self(parts))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Input {
    pub current: Option<String>,
    pub mesh: Option<String>,
    #[serde(default)]
    pub mesh_since: Option<f64>,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub busy: bool,
    #[serde(default)]
    pub failures: u32,
    #[serde(default)]
    pub last_attempt: Option<f64>,
    #[serde(default)]
    pub now: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plan {
    pub action: &'static str,
    pub reason: &'static str,
    pub target: Option<String>,
    pub retry_in: Option<f64>,
}

fn hold(reason: &'static str, retry_in: Option<f64>) -> Plan {
    Plan {
        action: "hold",
        reason,
        target: None,
        retry_in,
    }
}

fn finite(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite() && *v > 0.0)
}

#[must_use]
pub fn backoff(failures: u32) -> f64 {
    let exponent = failures.saturating_sub(1).min(8);
    let factor = 3_f64.powi(i32::try_from(exponent).unwrap_or(8));
    (BASE_BACKOFF * factor).min(MAX_BACKOFF)
}

#[must_use]
pub fn plan(input: &Input) -> Plan {
    let Some(mesh_text) = input.mesh.as_deref() else {
        return hold("mesh_unknown", None);
    };
    let (Some(current), Some(mesh)) = (
        input.current.as_deref().and_then(Version::parse),
        Version::parse(mesh_text),
    ) else {
        return hold("version_invalid", None);
    };
    if current == mesh {
        return Plan {
            action: "none",
            reason: "aligned",
            target: None,
            retry_in: None,
        };
    }
    if current > mesh {
        return hold("ahead_of_mesh", None);
    }
    if input.busy {
        return hold("busy", Some(BASE_BACKOFF));
    }
    if !input.verified {
        return hold("unverified", Some(BASE_BACKOFF));
    }
    if input.failures >= MAX_FAILURES {
        return hold("blocked_after_failures", None);
    }
    let now = if input.now.is_finite() {
        input.now
    } else {
        0.0
    };
    if let Some(since) = finite(input.mesh_since) {
        let age = now - since;
        if age < STABLE_SECONDS {
            return hold("mesh_not_stable", Some(STABLE_SECONDS - age.max(0.0)));
        }
    }
    if input.failures > 0
        && let Some(last) = finite(input.last_attempt)
    {
        let wait = backoff(input.failures);
        let elapsed = now - last;
        if elapsed < wait {
            return hold("backoff", Some(wait - elapsed.max(0.0)));
        }
    }
    Plan {
        action: "align",
        reason: "behind_mesh",
        target: Some(mesh_text.trim().trim_start_matches('v').to_owned()),
        retry_in: None,
    }
}

#[must_use]
pub fn plan_value(raw: &Value) -> Option<Plan> {
    serde_json::from_value::<Input>(raw.clone())
        .ok()
        .map(|input| plan(&input))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn input(current: &str, mesh: &str) -> Input {
        Input {
            current: Some(current.to_owned()),
            mesh: Some(mesh.to_owned()),
            mesh_since: Some(1_000.0),
            verified: true,
            busy: false,
            failures: 0,
            last_attempt: None,
            now: 5_000.0,
        }
    }

    #[test]
    fn parses_numeric_versions_only() {
        assert!(Version::parse("5.8.26").is_some());
        assert!(Version::parse("v5.8").is_some());
        assert!(Version::parse("5.8.26-rc1").is_none());
        assert!(Version::parse("5..1").is_none());
        assert!(Version::parse("1.2.3.4.5").is_none());
        assert!(Version::parse("").is_none());
        assert!(Version::parse("99999999999").is_none());
    }

    #[test]
    fn orders_numerically() {
        assert!(Version::parse("5.8.10") > Version::parse("5.8.9"));
        assert_eq!(Version::parse("5.8"), Version::parse("5.8.0"));
    }

    #[test]
    fn aligned_and_ahead_do_nothing() {
        assert_eq!(plan(&input("5.8.26", "5.8.26")).action, "none");
        let ahead = plan(&input("5.8.27", "5.8.26"));
        assert_eq!((ahead.action, ahead.reason), ("hold", "ahead_of_mesh"));
    }

    #[test]
    fn behind_aligns_in_one_hop_to_mesh() {
        let result = plan(&input("5.8.10", "5.8.26"));
        assert_eq!(result.action, "align");
        assert_eq!(result.target.as_deref(), Some("5.8.26"));
    }

    #[test]
    fn refuses_unverified_busy_unstable() {
        let mut item = input("5.8.10", "5.8.26");
        item.verified = false;
        assert_eq!(plan(&item).reason, "unverified");
        item.verified = true;
        item.busy = true;
        assert_eq!(plan(&item).reason, "busy");
        item.busy = false;
        item.mesh_since = Some(4_900.0);
        let waiting = plan(&item);
        assert_eq!(waiting.reason, "mesh_not_stable");
        assert_eq!(waiting.retry_in, Some(500.0));
    }

    #[test]
    fn backs_off_and_blocks_after_failures() {
        let mut item = input("5.8.10", "5.8.26");
        item.failures = 2;
        item.last_attempt = Some(4_900.0);
        assert_eq!(plan(&item).reason, "backoff");
        item.last_attempt = Some(1_000.0);
        assert_eq!(plan(&item).action, "align");
        item.failures = MAX_FAILURES;
        assert_eq!(plan(&item).reason, "blocked_after_failures");
    }

    #[test]
    fn backoff_is_capped() {
        assert!((backoff(1) - 300.0).abs() < f64::EPSILON);
        assert!((backoff(40) - MAX_BACKOFF).abs() < f64::EPSILON);
    }

    #[test]
    fn missing_or_invalid_versions_hold() {
        let mut item = input("5.8.10", "5.8.26");
        item.mesh = None;
        assert_eq!(plan(&item).reason, "mesh_unknown");
        item.mesh = Some("x".into());
        assert_eq!(plan(&item).reason, "version_invalid");
    }
}
