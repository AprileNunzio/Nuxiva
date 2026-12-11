use serde::Serialize;

use crate::kind::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Clean,
    Suspicious,
    Malicious,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub code: String,
    pub severity: Severity,
    pub detail: String,
}

impl Finding {
    #[must_use]
    pub fn new(code: &str, severity: Severity, detail: &str) -> Self {
        Self {
            code: code.to_owned(),
            severity,
            detail: detail.to_owned(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub name: String,
    pub kind: Kind,
    pub size: usize,
    pub verdict: Verdict,
    pub findings: Vec<Finding>,
}

impl Report {
    #[must_use]
    pub fn new(name: &str, kind: Kind, size: usize, mut findings: Vec<Finding>) -> Self {
        findings.sort_by(|a, b| b.severity.cmp(&a.severity).then(a.code.cmp(&b.code)));
        findings.dedup_by(|a, b| a.code == b.code);
        let top = findings.iter().map(|f| f.severity).max();
        let verdict = match top {
            Some(Severity::Critical) => Verdict::Malicious,
            Some(Severity::High | Severity::Medium) => Verdict::Suspicious,
            _ => Verdict::Clean,
        };
        Self {
            name: name.chars().take(200).collect(),
            kind,
            size,
            verdict,
            findings,
        }
    }

    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match self.verdict {
            Verdict::Clean => 0,
            Verdict::Suspicious => 10,
            Verdict::Malicious => 20,
        }
    }
}
