use serde::Serialize;

const MARGIN_CAP: f64 = 1.0e6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Marginal,
    Fail,
    ReferToProfessional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Application {
    Demonstration,
    General,
    SafetyCritical,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub value: f64,
    pub unit: &'static str,
    pub limit: f64,
    pub margin: f64,
    pub pass: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub kind: &'static str,
    pub provenance: &'static str,
    pub verdict: Verdict,
    pub checks: Vec<Check>,
    pub assumptions: Vec<&'static str>,
    pub review_required: bool,
}

#[must_use]
pub fn decide(checks: &[Check], application: Application) -> Verdict {
    if application == Application::SafetyCritical {
        return Verdict::ReferToProfessional;
    }
    if checks.iter().any(|c| !c.pass) {
        return Verdict::Fail;
    }
    if checks.iter().any(|c| c.margin < 0.15) {
        return Verdict::Marginal;
    }
    Verdict::Pass
}

#[must_use]
pub fn check_min(id: &'static str, value: f64, unit: &'static str, limit: f64) -> Check {
    let margin = if limit > 0.0 {
        (value / limit - 1.0).min(MARGIN_CAP)
    } else {
        MARGIN_CAP
    };
    Check {
        id,
        value,
        unit,
        limit,
        margin,
        pass: value >= limit,
    }
}

#[must_use]
pub fn check_max(id: &'static str, value: f64, unit: &'static str, limit: f64) -> Check {
    let margin = if value > 0.0 {
        (limit / value - 1.0).min(MARGIN_CAP)
    } else {
        MARGIN_CAP
    };
    Check {
        id,
        value,
        unit,
        limit,
        margin,
        pass: value <= limit,
    }
}

#[must_use]
pub fn finish(
    kind: &'static str,
    checks: Vec<Check>,
    assumptions: Vec<&'static str>,
    application: Application,
) -> Report {
    let verdict = decide(&checks, application);
    Report {
        kind,
        provenance: "calculated",
        verdict,
        checks,
        assumptions,
        review_required: application != Application::Demonstration,
    }
}
