use serde::Serialize;

use crate::config::{BPS, Config, MAX_INPUT_BYTES};
use crate::error::{SplitError, SplitResult};
use crate::lexicon::{Keyed, Lexicon};
use crate::structure::{Boundary, boundaries};
use crate::text::{fold, tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Structure,
    Connector,
    Warmup,
    Length,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Assessment {
    pub probe: bool,
    pub score_bps: u32,
    pub tokens: usize,
    pub reasons: Vec<Reason>,
    pub enumerated: bool,
}

const fn structure_bps(boundary: Boundary) -> u32 {
    match boundary {
        Boundary::Break => 8_000,
        Boundary::Terminal => 6_000,
        Boundary::Separator => 3_000,
    }
}

fn combine(chances: &[u32]) -> u32 {
    let miss = chances.iter().fold(u64::from(BPS), |acc, &p| {
        let keep = u64::from(BPS.saturating_sub(p.min(BPS)));
        acc.saturating_mul(keep)
            .checked_div(u64::from(BPS))
            .unwrap_or(0)
    });
    BPS.saturating_sub(u32::try_from(miss).unwrap_or(BPS))
}

pub fn assess(
    text: &str,
    lang: &str,
    lexicon: &Lexicon,
    keyed: &Keyed,
    config: &Config,
) -> SplitResult<Assessment> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(SplitError::InputTooLarge);
    }
    let folded = fold(text);
    let words = tokens(&folded);
    let count = words.len();
    let mut chances = Vec::new();
    let mut reasons = Vec::new();
    let found = boundaries(&folded, &words, config.side_tokens);
    let enumerated = found.iter().any(|b| b.kind == Boundary::Break);
    if !found.is_empty() {
        reasons.push(Reason::Structure);
        chances.extend(found.iter().map(|b| structure_bps(b.kind)));
    }
    let inner = words
        .iter()
        .enumerate()
        .skip(config.side_tokens)
        .take(count.saturating_sub(config.side_tokens.saturating_mul(2)));
    let mut connectors = 0_usize;
    for (_, word) in inner {
        let weight = lexicon.weight_bps(lang, &keyed.print(&word.text));
        if weight >= config.connector_bps {
            chances.push(weight.saturating_mul(4).checked_div(5).unwrap_or(0));
            connectors = connectors.saturating_add(1);
        }
    }
    if connectors > 0 {
        reasons.push(Reason::Connector);
    }
    let score_bps = combine(&chances);
    let warm = lexicon.samples(lang) < config.warmup && count >= config.probe_tokens;
    let long = count >= config.long_tokens;
    if warm {
        reasons.push(Reason::Warmup);
    }
    if long {
        reasons.push(Reason::Length);
    }
    let minimal = count >= config.side_tokens.saturating_mul(2).max(3);
    let probe = minimal && (score_bps >= config.gate_bps || warm || long);
    Ok(Assessment {
        probe,
        score_bps,
        tokens: count,
        reasons,
        enumerated,
    })
}
