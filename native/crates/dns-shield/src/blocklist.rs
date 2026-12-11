use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

const MAX_LISTED: usize = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Ads,
    Trackers,
    Malware,
    Phishing,
    Custom,
}

impl Category {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Ads => "ads",
            Self::Trackers => "trackers",
            Self::Malware => "malware",
            Self::Phishing => "phishing",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Block(Category),
}

#[derive(Debug, Default, Clone)]
pub struct Filter {
    blocked: HashMap<String, Category>,
    allowed: HashSet<String>,
}

#[must_use]
pub fn valid_domain(text: &str) -> bool {
    if text.is_empty() || text.len() > 253 || !text.contains('.') {
        return false;
    }
    text.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

fn clean(text: &str) -> Option<String> {
    let lower = text.trim().trim_end_matches('.').to_ascii_lowercase();
    valid_domain(&lower).then_some(lower)
}

fn host_entry(line: &str) -> Option<&str> {
    let mut parts = line.split_whitespace();
    let first = parts.next()?;
    let Some(second) = parts.next() else {
        return Some(first);
    };
    matches!(first, "0.0.0.0" | "127.0.0.1" | "::" | "::1").then_some(second)
}

fn adblock_entry(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("||")?;
    let end = rest.find('^')?;
    let (domain, tail) = rest.split_at(end);
    (tail == "^" && !domain.contains('/') && !domain.contains('*')).then_some(domain)
}

#[must_use]
pub fn parse_list(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with(['!', '[', '@']) {
            continue;
        }
        let candidate = if line.starts_with("||") {
            adblock_entry(line)
        } else {
            host_entry(line)
        };
        if let Some(domain) = candidate.and_then(clean) {
            if !matches!(
                domain.as_str(),
                "localhost.localdomain" | "local.localdomain"
            ) {
                out.push(domain);
            }
        }
    }
    out
}

fn parents(name: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(name);
    std::iter::from_fn(move || {
        let current = rest?;
        rest = current.split_once('.').map(|(_, tail)| tail);
        current.contains('.').then_some(current)
    })
}

impl Filter {
    pub fn block_all<I: IntoIterator<Item = String>>(&mut self, category: Category, domains: I) {
        for domain in domains {
            if self.blocked.len() >= MAX_LISTED {
                return;
            }
            self.blocked.entry(domain).or_insert(category);
        }
    }

    pub fn allow_all<I: IntoIterator<Item = String>>(&mut self, domains: I) {
        for domain in domains.into_iter().filter_map(|d| clean(&d)) {
            self.allowed.insert(domain);
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.blocked.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocked.is_empty()
    }

    #[must_use]
    pub fn check(&self, name: &str) -> Verdict {
        if parents(name).any(|suffix| self.allowed.contains(suffix)) {
            return Verdict::Allow;
        }
        parents(name)
            .find_map(|suffix| self.blocked.get(suffix))
            .map_or(Verdict::Allow, |category| Verdict::Block(*category))
    }
}
