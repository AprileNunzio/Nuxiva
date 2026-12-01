use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::config::{Config, HARD_MAX_TASKS, MAX_INPUT_BYTES, MAX_TASK_BYTES};
use crate::error::{SplitError, SplitResult};
use crate::schedule::{Wave, waves};
use crate::text::{containment_bps, find, fold, ratio_bps, skeleton, tokens};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Proposed {
    pub text: String,
    #[serde(default)]
    pub span: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub after: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Proposal {
    pub tasks: Vec<Proposed>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Act,
    Ask,
}

impl Kind {
    fn parse(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("ask") {
            Self::Ask
        } else {
            Self::Act
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Task {
    pub id: usize,
    pub text: String,
    pub span: String,
    pub kind: Kind,
    pub after: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub multi: bool,
    pub tasks: Vec<Task>,
    pub waves: Vec<Wave>,
    pub gaps: Vec<String>,
    pub coverage_bps: u32,
}

impl Plan {
    #[must_use]
    pub fn single() -> Self {
        Self {
            multi: false,
            tasks: Vec::new(),
            waves: Vec::new(),
            gaps: Vec::new(),
            coverage_bps: 0,
        }
    }
}

struct Located {
    origin: usize,
    start: usize,
    end: usize,
    text: String,
    span: String,
    kind: Kind,
    after: Vec<usize>,
}

fn clean(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn locate(
    whole: &[char],
    span: &[char],
    claimed: &[(usize, usize)],
) -> SplitResult<(usize, usize)> {
    let mut from = 0_usize;
    let mut overlapped = false;
    while let Some(at) = find(whole, span, from) {
        let end = at.saturating_add(span.len());
        if claimed.iter().all(|&(s, e)| end <= s || at >= e) {
            return Ok((at, end));
        }
        overlapped = true;
        from = at.saturating_add(1);
    }
    Err(if overlapped {
        SplitError::Overlapping
    } else {
        SplitError::Ungrounded
    })
}

pub fn validate(text: &str, proposal: &Proposal, config: &Config) -> SplitResult<Plan> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(SplitError::InputTooLarge);
    }
    if proposal.tasks.len() > HARD_MAX_TASKS.max(config.max_tasks) {
        return Err(SplitError::TooManyTasks);
    }
    let whole = skeleton(text);
    let mut located: Vec<Located> = Vec::new();
    let mut seen: BTreeSet<Vec<char>> = BTreeSet::new();
    let mut claimed: Vec<(usize, usize)> = Vec::new();
    for (origin, raw) in proposal.tasks.iter().enumerate() {
        let body = clean(&raw.text);
        let span = if raw.span.trim().is_empty() {
            body.clone()
        } else {
            clean(&raw.span)
        };
        if body.len() > MAX_TASK_BYTES || span.len() > MAX_TASK_BYTES {
            return Err(SplitError::InvalidProposal);
        }
        let body_chars = skeleton(&body);
        let span_chars = skeleton(&span);
        if body_chars.is_empty() || span_chars.is_empty() {
            continue;
        }
        if containment_bps(&body_chars, &whole) < config.grounding_bps {
            return Err(SplitError::Ungrounded);
        }
        if !seen.insert(body_chars) {
            continue;
        }
        let (start, end) = locate(&whole, &span_chars, &claimed)?;
        claimed.push((start, end));
        located.push(Located {
            origin,
            start,
            end,
            text: body,
            span,
            kind: Kind::parse(&raw.kind),
            after: raw.after.clone(),
        });
    }
    if located.len() > config.max_tasks {
        return Err(SplitError::TooManyTasks);
    }
    if located.len() < 2 {
        return Ok(Plan::single());
    }
    located.sort_by_key(|l| l.start);
    let order: Vec<usize> = located.iter().map(|l| l.origin).collect();
    let tasks: Vec<Task> = located
        .iter()
        .enumerate()
        .map(|(id, l)| {
            let mut after: Vec<usize> = l
                .after
                .iter()
                .filter_map(|o| order.iter().position(|x| x == o))
                .filter(|&d| d != id)
                .collect();
            after.sort_unstable();
            after.dedup();
            Task {
                id,
                text: l.text.clone(),
                span: l.span.clone(),
                kind: l.kind,
                after,
            }
        })
        .collect();
    let covered = coverage(&whole, &located);
    if covered < config.coverage_bps {
        return Err(SplitError::LowCoverage);
    }
    let schedule = waves(&tasks)?;
    Ok(Plan {
        multi: true,
        gaps: gaps(&whole, &located, config.max_gap_tokens),
        tasks,
        waves: schedule,
        coverage_bps: covered,
    })
}

fn coverage(whole: &[char], located: &[Located]) -> u32 {
    let letters = whole.iter().filter(|c| **c != ' ').count();
    let inside = whole
        .iter()
        .enumerate()
        .filter(|(i, c)| **c != ' ' && located.iter().any(|l| *i >= l.start && *i < l.end))
        .count();
    ratio_bps(inside, letters)
}

fn gaps(whole: &[char], located: &[Located], limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    for pair in located.windows(2) {
        let [left, right] = pair else { continue };
        if right.start <= left.end {
            continue;
        }
        let between: String = whole
            .get(left.end..right.start)
            .unwrap_or_default()
            .iter()
            .collect();
        let words: Vec<String> = between.split_whitespace().map(str::to_owned).collect();
        if !words.is_empty() && words.len() <= limit {
            out.extend(words);
        }
    }
    out
}

pub fn enumerated(text: &str, config: &Config) -> SplitResult<Plan> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(SplitError::InputTooLarge);
    }
    let folded = fold(text);
    let words = tokens(&folded);
    let cuts = crate::structure::boundaries(&folded, &words, config.side_tokens);
    let keep = crate::structure::content(&folded, &words);
    let mut pieces: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if keep.get(index).copied().unwrap_or(false) {
            current.push(&word.text);
        }
        let cut = cuts
            .iter()
            .any(|c| c.after == index && c.kind == crate::structure::Boundary::Break);
        if cut && !current.is_empty() {
            pieces.push(current.join(" "));
            current.clear();
        }
    }
    if !current.is_empty() {
        pieces.push(current.join(" "));
    }
    if pieces.len() < 2 {
        return Ok(Plan::single());
    }
    let proposal = Proposal {
        tasks: pieces
            .into_iter()
            .map(|p| Proposed {
                text: p,
                span: String::new(),
                kind: String::new(),
                after: Vec::new(),
            })
            .collect(),
    };
    validate(text, &proposal, config)
}
