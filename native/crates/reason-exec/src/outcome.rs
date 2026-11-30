#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Evidence {
    Verified,
    #[default]
    Unverified,
    Contradicted,
}

impl Evidence {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Unverified => "unverified",
            Self::Contradicted => "contradicted",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "verified" => Some(Self::Verified),
            "unverified" => Some(Self::Unverified),
            "contradicted" => Some(Self::Contradicted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub output: String,
    pub evidence: Evidence,
}

impl Outcome {
    #[must_use]
    pub fn new(output: impl Into<String>, evidence: Evidence) -> Self {
        Self {
            output: output.into(),
            evidence,
        }
    }
}

impl From<String> for Outcome {
    fn from(output: String) -> Self {
        Self::new(output, Evidence::Unverified)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Done(String),
    Replayed(String),
    Contradicted,
    Failed,
    Denied,
    AwaitingConsent(String),
    Indeterminate,
    Missing,
    Skipped,
    Cancelled,
}

impl Status {
    #[must_use]
    pub fn output(&self) -> Option<&str> {
        match self {
            Self::Done(out) | Self::Replayed(out) => Some(out),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    pub step: String,
    pub status: Status,
    pub attempts: u8,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    pub steps: Vec<StepReport>,
}

impl Report {
    #[must_use]
    pub fn get(&self, step: &str) -> Option<&StepReport> {
        self.steps.iter().find(|s| s.step == step)
    }

    #[must_use]
    pub fn complete(&self) -> bool {
        self.steps
            .iter()
            .all(|s| matches!(s.status, Status::Done(_) | Status::Replayed(_)))
    }

    #[must_use]
    pub fn needs_human(&self) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| {
                matches!(
                    s.status,
                    Status::Indeterminate
                        | Status::Denied
                        | Status::Contradicted
                        | Status::AwaitingConsent(_)
                )
            })
            .map(|s| s.step.as_str())
            .collect()
    }

    #[must_use]
    pub fn unverified(&self) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| s.status.output().is_some() && s.evidence == Evidence::Unverified)
            .map(|s| s.step.as_str())
            .collect()
    }

    #[must_use]
    pub fn awaiting(&self) -> Vec<(&str, &str)> {
        self.steps
            .iter()
            .filter_map(|s| match &s.status {
                Status::AwaitingConsent(id) => Some((s.step.as_str(), id.as_str())),
                _ => None,
            })
            .collect()
    }
}
