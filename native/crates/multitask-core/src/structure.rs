use crate::text::{Gap, Token, classify};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    Separator,
    Terminal,
    Break,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    pub after: usize,
    pub kind: Boundary,
    pub at: usize,
}

fn gap_between(folded: &str, words: &[Token], index: usize) -> Gap {
    let start = words.get(index).map_or(0, |t| t.end);
    let end = words
        .get(index.saturating_add(1))
        .map_or(folded.len(), |t| t.start);
    folded.get(start..end).map_or(Gap::Space, classify)
}

fn decimal(words: &[Token], index: usize, folded: &str) -> bool {
    let left = words.get(index);
    let right = words.get(index.saturating_add(1));
    match (left, right) {
        (Some(l), Some(r)) => {
            let between = folded.get(l.end..r.start).unwrap_or_default();
            l.numeric() && r.numeric() && between.chars().count() == 1
        }
        _ => false,
    }
}

fn marker(folded: &str, words: &[Token], index: usize) -> bool {
    let Some(word) = words.get(index) else {
        return false;
    };
    let before = match index.checked_sub(1) {
        Some(prev) => gap_between(folded, words, prev),
        None => Gap::Break,
    };
    let after = folded
        .get(word.end..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|c| matches!(c, '.' | ')' | '\u{FF09}' | '\u{3001}'));
    (word.numeric() || word.text.chars().count() == 1) && before == Gap::Break && after
}

#[must_use]
pub fn content(folded: &str, words: &[Token]) -> Vec<bool> {
    (0..words.len())
        .map(|i| !marker(folded, words, i))
        .collect()
}

#[must_use]
pub fn boundaries(folded: &str, words: &[Token], side: usize) -> Vec<Cut> {
    let keep = content(folded, words);
    let total = keep.iter().filter(|k| **k).count();
    let mut out = Vec::new();
    let mut seen = 0_usize;
    for index in 0..words.len().saturating_sub(1) {
        if keep.get(index).copied().unwrap_or(false) {
            seen = seen.saturating_add(1);
        }
        if decimal(words, index, folded) {
            continue;
        }
        let kind = match gap_between(folded, words, index) {
            Gap::Break => Boundary::Break,
            Gap::Terminal => Boundary::Terminal,
            Gap::Separator => Boundary::Separator,
            Gap::Space => continue,
        };
        let since = out.last().map_or(0, |c: &Cut| c.at);
        let left = seen.saturating_sub(since);
        let right = total.saturating_sub(seen);
        if left >= side && right >= side {
            out.push(Cut {
                after: index,
                kind,
                at: seen,
            });
        }
    }
    out
}
