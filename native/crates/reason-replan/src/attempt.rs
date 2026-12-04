use std::collections::BTreeSet;

use reason_exec::{Report, Status};

use crate::error::{ReplanError, ReplanResult};

pub const MAX_ARG_KEYS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Failed,
    Missing,
    Contradicted,
    Indeterminate,
}

impl Kind {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::Missing => "missing",
            Self::Contradicted => "contradicted",
            Self::Indeterminate => "indeterminate",
        }
    }

    #[must_use]
    pub const fn needs_human(self) -> bool {
        matches!(self, Self::Contradicted | Self::Indeterminate)
    }
}

#[must_use]
pub fn kind_of(status: &Status) -> Option<Kind> {
    match status {
        Status::Failed => Some(Kind::Failed),
        Status::Missing => Some(Kind::Missing),
        Status::Contradicted => Some(Kind::Contradicted),
        Status::Indeterminate => Some(Kind::Indeterminate),
        _ => None,
    }
}

fn name_ok(text: &str, extra: &[u8]) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || extra.contains(&b)
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub capability: String,
    pub arg_keys: Vec<String>,
    pub kind: Kind,
}

impl Attempt {
    pub fn new(capability: &str, arg_keys: &[&str], kind: Kind) -> ReplanResult<Self> {
        if !name_ok(capability, b".-:/") {
            return Err(ReplanError::Invalid("capability"));
        }
        if arg_keys.len() > MAX_ARG_KEYS || !arg_keys.iter().all(|k| name_ok(k, b"")) {
            return Err(ReplanError::Invalid("args"));
        }
        let keys: BTreeSet<&str> = arg_keys.iter().copied().collect();
        Ok(Self {
            capability: capability.to_owned(),
            arg_keys: keys.into_iter().map(str::to_owned).collect(),
            kind,
        })
    }

    #[must_use]
    pub fn fingerprint(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(self.capability.as_bytes());
        hasher.update(&[0]);
        hasher.update(self.kind.key().as_bytes());
        for key in &self.arg_keys {
            hasher.update(&[0]);
            hasher.update(key.as_bytes());
        }
        hasher.finalize().to_hex().to_string()
    }
}

pub fn from_report<F>(report: &Report, mut describe: F) -> ReplanResult<Vec<Attempt>>
where
    F: FnMut(&str) -> Option<(String, Vec<String>)>,
{
    let mut out = Vec::new();
    for step in &report.steps {
        let Some(kind) = kind_of(&step.status) else {
            continue;
        };
        let (capability, keys) = describe(&step.step).ok_or(ReplanError::Invalid("step"))?;
        let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        out.push(Attempt::new(&capability, &refs, kind)?);
    }
    Ok(out)
}
