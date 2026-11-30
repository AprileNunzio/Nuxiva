pub const MIN_QUOTE_WORDS: usize = 3;
pub const MAX_QUOTE_CHARS: usize = 400;
const MARKER_WINDOW: usize = 8;

const PAIRS: [(char, char); 3] = [('«', '»'), ('“', '”'), ('"', '"')];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub text: String,
    pub index: Option<usize>,
}

fn marker_after(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    let end = from.saturating_add(MARKER_WINDOW).min(chars.len());
    while i < end {
        if chars.get(i) == Some(&'[') {
            return number_until_bracket(chars, i.saturating_add(1)).map(|(n, _)| n);
        }
        i = i.saturating_add(1);
    }
    None
}

fn number_until_bracket(chars: &[char], start: usize) -> Option<(usize, usize)> {
    let mut value: usize = 0;
    let mut i = start;
    let mut digits = 0usize;
    while let Some(c) = chars.get(i) {
        if let Some(d) = c.to_digit(10) {
            value = value
                .checked_mul(10)?
                .checked_add(usize::try_from(d).ok()?)?;
            digits = digits.saturating_add(1);
            if digits > 3 {
                return None;
            }
        } else if *c == ']' && digits > 0 {
            return Some((value, i));
        } else {
            return None;
        }
        i = i.saturating_add(1);
    }
    None
}

pub fn markers(text: &str) -> Vec<usize> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars.get(i) == Some(&'[') {
            if let Some((n, end)) = number_until_bracket(&chars, i.saturating_add(1)) {
                out.push(n);
                i = end;
            }
        }
        i = i.saturating_add(1);
    }
    out
}

pub fn quotes(text: &str) -> Vec<Quote> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let Some(&c) = chars.get(i) else { break };
        let Some(&(_, close)) = PAIRS.iter().find(|(open, _)| *open == c) else {
            i = i.saturating_add(1);
            continue;
        };
        let start = i.saturating_add(1);
        let Some(offset) = chars
            .get(start..)
            .and_then(|rest| rest.iter().position(|&x| x == close))
        else {
            break;
        };
        let end = start.saturating_add(offset);
        let body: String = chars.get(start..end).unwrap_or_default().iter().collect();
        let words = body.split_whitespace().count();
        if words >= MIN_QUOTE_WORDS && body.chars().count() <= MAX_QUOTE_CHARS {
            out.push(Quote {
                text: body.trim().to_owned(),
                index: marker_after(&chars, end.saturating_add(1)),
            });
        }
        i = end.saturating_add(1);
    }
    out
}
