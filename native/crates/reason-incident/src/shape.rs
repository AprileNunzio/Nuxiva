pub const MAX_SHAPE: usize = 240;
const LINES: usize = 3;

fn hex_like(word: &str) -> bool {
    word.len() >= 8 && word.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

fn mask_word(raw: &str) -> String {
    let word = raw.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '/' | '\\' | '#'));
    if word.is_empty() {
        return String::new();
    }
    if word.contains('/') || word.contains('\\') {
        return "<path>".to_owned();
    }
    if word.chars().any(|c| c.is_ascii_digit()) || hex_like(word) {
        return "#".to_owned();
    }
    word.to_lowercase()
}

#[must_use]
pub fn mask(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()).take(LINES) {
        for word in line.split_whitespace() {
            let masked = mask_word(word);
            if masked.is_empty() {
                continue;
            }
            if out.len().saturating_add(masked.len()) >= MAX_SHAPE {
                return out.trim_end().to_owned();
            }
            out.push_str(&masked);
            out.push(' ');
        }
        out.push('|');
        out.push(' ');
    }
    out.trim_end().to_owned()
}

#[must_use]
pub fn fingerprint(source: &str, text: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(source.as_bytes());
    hasher.update(&[0]);
    hasher.update(mask(text).as_bytes());
    hasher
        .finalize()
        .to_hex()
        .to_string()
        .chars()
        .take(32)
        .collect()
}
