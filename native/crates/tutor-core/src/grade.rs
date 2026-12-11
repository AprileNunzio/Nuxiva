use serde::Serialize;

use crate::fsrs::Rating;

pub const MAX_ANSWER: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub rating: Rating,
    pub similarity: f64,
    pub exact: bool,
}

fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

#[must_use]
pub fn normalize(text: &str) -> String {
    let lowered: String = text
        .chars()
        .take(MAX_ANSWER)
        .flat_map(char::to_lowercase)
        .map(fold)
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == ',' || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect();
    lowered
        .split_whitespace()
        .map(|w| w.trim_matches(|c| c == '.' || c == ',' || c == '-'))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn number(text: &str) -> Option<f64> {
    let value: f64 = text.replace(',', ".").parse().ok()?;
    value.is_finite().then_some(value)
}

#[must_use]
pub fn distance(a: &[char], b: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len().saturating_add(1)];
    for (i, ca) in a.iter().enumerate() {
        if let Some(first) = current.first_mut() {
            *first = i.saturating_add(1);
        }
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let deletion = previous
                .get(j.saturating_add(1))
                .copied()
                .unwrap_or(usize::MAX)
                .saturating_add(1);
            let insertion = current
                .get(j)
                .copied()
                .unwrap_or(usize::MAX)
                .saturating_add(1);
            let substitution = previous
                .get(j)
                .copied()
                .unwrap_or(usize::MAX)
                .saturating_add(cost);
            if let Some(cell) = current.get_mut(j.saturating_add(1)) {
                *cell = deletion.min(insertion).min(substitution);
            }
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous.last().copied().unwrap_or(0)
}

#[must_use]
pub fn grade(expected: &str, given: &str) -> Verdict {
    let want = normalize(expected);
    let got = normalize(given);
    if got.is_empty() {
        return Verdict {
            rating: Rating::Again,
            similarity: 0.0,
            exact: false,
        };
    }
    if let (Some(a), Some(b)) = (number(&want), number(&got)) {
        let exact = (a - b).abs() <= 1e-9 * a.abs().max(1.0);
        let rating = if exact { Rating::Good } else { Rating::Again };
        return Verdict {
            rating,
            similarity: if exact { 1.0 } else { 0.0 },
            exact,
        };
    }
    if want == got {
        return Verdict {
            rating: Rating::Good,
            similarity: 1.0,
            exact: true,
        };
    }
    let a: Vec<char> = want.chars().collect();
    let b: Vec<char> = got.chars().collect();
    let longest = a.len().max(b.len()).max(1);
    #[allow(clippy::cast_precision_loss)]
    let similarity = 1.0 - distance(&a, &b) as f64 / longest as f64;
    let rating = if similarity >= 0.85 {
        Rating::Hard
    } else {
        Rating::Again
    };
    Verdict {
        rating,
        similarity: (similarity * 1000.0).round() / 1000.0,
        exact: false,
    }
}
