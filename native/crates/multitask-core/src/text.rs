use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;

const BREAKS: &[char] = &[
    '\n', '\r', ';', '\u{FF1B}', '\u{061B}', '\u{2022}', '\u{25E6}', '\u{25AA}', '\u{2023}',
    '\u{25CF}', '\u{2043}', '\u{2029}', '\u{2028}',
];
const TERMINALS: &[char] = &[
    '.', '!', '?', '\u{3002}', '\u{FF01}', '\u{FF1F}', '\u{FF0E}', '\u{061F}', '\u{06D4}',
    '\u{0964}', '\u{0965}', '\u{2026}', '\u{203C}', '\u{2047}', '\u{2048}', '\u{2049}', '\u{1362}',
    '\u{104B}', '\u{0F0D}',
];
const SEPARATORS: &[char] = &[
    ',', '\u{FF0C}', '\u{3001}', '\u{060C}', '\u{FE10}', '\u{FE50}', '\u{FF64}', '\u{1363}',
    '\u{104A}', ':', '\u{FF1A}',
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gap {
    Space,
    Separator,
    Terminal,
    Break,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl Token {
    #[must_use]
    pub fn numeric(&self) -> bool {
        !self.text.is_empty() && self.text.chars().all(char::is_numeric)
    }
}

#[must_use]
pub fn fold(text: &str) -> String {
    text.nfkc().flat_map(char::to_lowercase).collect()
}

fn wordish(c: char) -> bool {
    c.is_alphanumeric()
}

#[must_use]
pub fn tokens(folded: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (index, c) in folded.char_indices() {
        match (wordish(c), start) {
            (true, None) => start = Some(index),
            (false, Some(from)) => {
                push(&mut out, folded, from, index);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        push(&mut out, folded, from, folded.len());
    }
    out
}

fn push(out: &mut Vec<Token>, folded: &str, start: usize, end: usize) {
    if let Some(text) = folded.get(start..end) {
        out.push(Token {
            start,
            end,
            text: text.to_owned(),
        });
    }
}

#[must_use]
pub fn classify(between: &str) -> Gap {
    let mut gap = Gap::Space;
    for c in between.chars() {
        let kind = if BREAKS.contains(&c) {
            Gap::Break
        } else if TERMINALS.contains(&c) {
            Gap::Terminal
        } else if SEPARATORS.contains(&c) {
            Gap::Separator
        } else {
            Gap::Space
        };
        gap = gap.max(kind);
    }
    gap
}

#[must_use]
pub fn skeleton(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    let mut spaced = true;
    for c in fold(text).chars() {
        if wordish(c) {
            out.push(c);
            spaced = false;
        } else if !spaced {
            out.push(' ');
            spaced = true;
        }
    }
    while out.last() == Some(&' ') {
        out.pop();
    }
    out
}

#[must_use]
pub fn grams(chars: &[char]) -> BTreeSet<[char; 3]> {
    chars
        .windows(3)
        .filter_map(|w| match w {
            [a, b, c] => Some([*a, *b, *c]),
            _ => None,
        })
        .collect()
}

#[must_use]
pub fn containment_bps(part: &[char], whole: &[char]) -> u32 {
    if part.is_empty() {
        return 0;
    }
    if part.len() < 3 {
        let found = find(whole, part, 0).is_some();
        return if found { crate::config::BPS } else { 0 };
    }
    let mine = grams(part);
    let theirs = grams(whole);
    let shared = mine.iter().filter(|g| theirs.contains(*g)).count();
    ratio_bps(shared, mine.len())
}

#[must_use]
pub fn ratio_bps(part: usize, whole: usize) -> u32 {
    if whole == 0 {
        return 0;
    }
    let scaled = (part as u128).saturating_mul(u128::from(crate::config::BPS));
    let value = scaled.checked_div(whole as u128).unwrap_or(0);
    u32::try_from(value.min(u128::from(crate::config::BPS))).unwrap_or(crate::config::BPS)
}

#[must_use]
pub fn find(haystack: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let last = haystack.len().saturating_sub(needle.len());
    (from..=last).find(|&at| haystack.get(at..at.saturating_add(needle.len())) == Some(needle))
}
