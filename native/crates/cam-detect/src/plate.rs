use serde::Serialize;

const LETTERS: &str = "ABCDEFGHJKLMNPRSTVWXYZ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Current,
    Legacy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plate {
    pub text: String,
    pub format: Format,
    pub corrections: u8,
}

fn to_letter(c: char) -> Option<char> {
    match c {
        '8' => Some('B'),
        '5' => Some('S'),
        '2' => Some('Z'),
        '6' => Some('G'),
        '4' => Some('A'),
        '0' => Some('D'),
        _ => None,
    }
}

fn to_digit(c: char) -> Option<char> {
    match c {
        'O' | 'Q' | 'D' => Some('0'),
        'I' | 'L' => Some('1'),
        'B' => Some('8'),
        'S' => Some('5'),
        'Z' => Some('2'),
        'G' => Some('6'),
        'A' => Some('4'),
        _ => None,
    }
}

fn fix(c: char, want_letter: bool, fixed: &mut u8) -> Option<char> {
    let is_letter = LETTERS.contains(c);
    if want_letter {
        if is_letter {
            return Some(c);
        }
        let mapped = to_letter(c)?;
        *fixed = fixed.saturating_add(1);
        return Some(mapped);
    }
    if c.is_ascii_digit() {
        return Some(c);
    }
    let mapped = to_digit(c)?;
    *fixed = fixed.saturating_add(1);
    Some(mapped)
}

fn clean(raw: &str) -> Vec<char> {
    raw.chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.' | '·' | '_'))
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn pattern(chars: &[char], pattern: &[bool]) -> Option<(String, u8)> {
    if chars.len() != pattern.len() {
        return None;
    }
    let mut fixed = 0u8;
    let mut out = String::new();
    for (c, want) in chars.iter().zip(pattern) {
        out.push(fix(*c, *want, &mut fixed)?);
    }
    Some((out, fixed))
}

#[must_use]
pub fn parse(raw: &str) -> Option<Plate> {
    let chars = clean(raw);
    if chars.len() > 8 {
        return None;
    }
    let current = [true, true, false, false, false, true, true];
    if let Some((text, corrections)) = pattern(&chars, &current) {
        return Some(Plate {
            text,
            format: Format::Current,
            corrections,
        });
    }
    for digits in [5usize, 6] {
        let mut legacy = vec![true, true];
        legacy.extend(std::iter::repeat_n(false, digits));
        if let Some((text, corrections)) = pattern(&chars, &legacy) {
            return Some(Plate {
                text,
                format: Format::Legacy,
                corrections,
            });
        }
    }
    None
}

#[must_use]
pub fn confidence(plate: &Plate, ocr: f32) -> f32 {
    let penalty = f32::from(plate.corrections) * 0.12;
    (ocr - penalty).clamp(0.0, 1.0)
}
