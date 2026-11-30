use std::collections::HashMap;

use serde::Serialize;

use crate::extract::{markers, quotes};
use crate::normal::{joined, words};

pub const MAX_ANSWER_BYTES: usize = 16 * 1024;
pub const MAX_SOURCE_BYTES: usize = 600 * 1024;
pub const MAX_SOURCES: usize = 16;
pub const MAX_CITATIONS: usize = 64;
pub const CLOSE_BPS: u32 = 9_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Exact,
    Close,
    NotFound,
    BadIndex,
}

impl Verdict {
    #[must_use]
    pub const fn confirmed(self) -> bool {
        matches!(self, Self::Exact | Self::Close)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Citation {
    pub quote: Option<String>,
    pub index: Option<usize>,
    pub verdict: Verdict,
    pub source: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Report {
    pub citations: Vec<Citation>,
    pub truncated: bool,
}

impl Report {
    #[must_use]
    pub fn confirmed(&self) -> bool {
        self.citations.iter().all(|c| c.verdict.confirmed())
    }

    #[must_use]
    pub fn failing(&self) -> Vec<&Citation> {
        self.citations
            .iter()
            .filter(|c| !c.verdict.confirmed())
            .collect()
    }
}

struct Source {
    words: Vec<String>,
    flat: String,
}

fn cap(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.get(..end).unwrap_or_default()
}

fn similarity_bps(needle: &[String], hay: &[String]) -> u32 {
    let m = needle.len();
    if m == 0 || hay.len() < m {
        return 0;
    }
    let mut want: HashMap<&str, usize> = HashMap::new();
    for w in needle {
        let slot = want.entry(w.as_str()).or_insert(0);
        *slot = slot.saturating_add(1);
    }
    let mut have: HashMap<&str, usize> = HashMap::new();
    let mut hits: usize = 0;
    let mut best: usize = 0;
    for (i, w) in hay.iter().enumerate() {
        if let Some(old) = i.checked_sub(m).and_then(|j| hay.get(j)) {
            let slot = have.entry(old.as_str()).or_insert(0);
            if want.get(old.as_str()).is_some_and(|&n| *slot <= n) {
                hits = hits.saturating_sub(1);
            }
            *slot = slot.saturating_sub(1);
        }
        let slot = have.entry(w.as_str()).or_insert(0);
        *slot = slot.saturating_add(1);
        if want.get(w.as_str()).is_some_and(|&n| *slot <= n) {
            hits = hits.saturating_add(1);
        }
        best = best.max(hits);
    }
    u32::try_from(best.saturating_mul(10_000).checked_div(m).unwrap_or(0)).unwrap_or(0)
}

fn locate(needle: &[String], sources: &[Source], only: Option<usize>) -> (Verdict, Option<usize>) {
    let flat = joined(needle);
    let candidates: Vec<usize> = only.map_or_else(|| (0..sources.len()).collect(), |n| vec![n]);
    for &i in &candidates {
        if sources.get(i).is_some_and(|s| s.flat.contains(&flat)) {
            return (Verdict::Exact, Some(i.saturating_add(1)));
        }
    }
    for &i in &candidates {
        if sources
            .get(i)
            .is_some_and(|s| similarity_bps(needle, &s.words) >= CLOSE_BPS)
        {
            return (Verdict::Close, Some(i.saturating_add(1)));
        }
    }
    (Verdict::NotFound, None)
}

#[must_use]
pub fn check(answer: &str, sources: &[&str]) -> Report {
    let answer = cap(answer, MAX_ANSWER_BYTES);
    let prepared: Vec<Source> = sources
        .iter()
        .take(MAX_SOURCES)
        .map(|s| {
            let words = words(cap(s, MAX_SOURCE_BYTES));
            let flat = joined(&words);
            Source { words, flat }
        })
        .collect();
    let count = prepared.len();
    let valid = |n: usize| n >= 1 && n <= count;
    let mut report = Report::default();
    for quote in quotes(answer) {
        if report.citations.len() >= MAX_CITATIONS {
            report.truncated = true;
            return report;
        }
        let needle = words(&quote.text);
        let (verdict, source) = match quote.index {
            Some(n) if !valid(n) => (Verdict::BadIndex, None),
            Some(n) => locate(&needle, &prepared, Some(n.saturating_sub(1))),
            None => locate(&needle, &prepared, None),
        };
        report.citations.push(Citation {
            quote: Some(quote.text),
            index: quote.index,
            verdict,
            source,
        });
    }
    for n in markers(answer).into_iter().filter(|&n| !valid(n)) {
        if report.citations.len() >= MAX_CITATIONS {
            report.truncated = true;
            break;
        }
        if report
            .citations
            .iter()
            .any(|c| c.index == Some(n) && c.verdict == Verdict::BadIndex)
        {
            continue;
        }
        report.citations.push(Citation {
            quote: None,
            index: Some(n),
            verdict: Verdict::BadIndex,
            source: None,
        });
    }
    report
}
