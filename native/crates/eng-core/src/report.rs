use serde::Serialize;
use serde_json::{Map, Number, Value};

const MARGIN_CAP: f64 = 1.0e6;
const MARGIN_WARN: f64 = 0.15;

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
    pub values: Map<String, Value>,
    pub assumptions: Vec<&'static str>,
    pub review_required: bool,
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
pub fn check_rule(id: &'static str, ok: bool, warning: bool) -> Check {
    let (margin, pass) = if !ok {
        (-1.0, false)
    } else if warning {
        (0.0, true)
    } else {
        (MARGIN_CAP, true)
    };
    Check {
        id,
        value: f64::from(u8::from(ok)),
        unit: "rule",
        limit: 1.0,
        margin,
        pass,
    }
}

pub fn put(values: &mut Map<String, Value>, key: &str, value: f64) {
    let rounded = (value * 1.0e4).round() / 1.0e4;
    if let Some(number) = Number::from_f64(rounded) {
        values.insert(key.to_owned(), Value::Number(number));
    }
}

#[must_use]
pub fn finish(
    kind: &'static str,
    checks: Vec<Check>,
    values: Map<String, Value>,
    assumptions: Vec<&'static str>,
    application: Application,
) -> Report {
    let verdict = if application == Application::SafetyCritical {
        Verdict::ReferToProfessional
    } else if checks.iter().any(|c| !c.pass) {
        Verdict::Fail
    } else if checks.iter().any(|c| c.margin < MARGIN_WARN) {
        Verdict::Marginal
    } else {
        Verdict::Pass
    };
    Report {
        kind,
        provenance: "calculated",
        verdict,
        checks,
        values,
        assumptions,
        review_required: application != Application::Demonstration,
    }
}
