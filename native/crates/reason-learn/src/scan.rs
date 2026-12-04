use std::collections::BTreeMap;

const MIN_TOKEN: usize = 24;
const ENTROPY_MIN: f64 = 3.6;
const MAX_LINE: usize = 2_000;
const PREFIXES: [&str; 7] = ["ghp_", "gho_", "github_pat_", "sk-", "AKIA", "xox", "AIza"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    Invisible,
    PrivateKey,
    Secret,
    Blob,
}

impl Finding {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Invisible => "invisible",
            Self::PrivateKey => "private_key",
            Self::Secret => "secret",
            Self::Blob => "blob",
        }
    }
}

fn hidden(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
        || matches!(
            c,
            '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

fn entropy(token: &str) -> f64 {
    let mut counts: BTreeMap<u8, u32> = BTreeMap::new();
    for b in token.bytes() {
        let slot = counts.entry(b).or_insert(0);
        *slot = slot.saturating_add(1);
    }
    let total = f64::from(u32::try_from(token.len()).unwrap_or(u32::MAX));
    counts
        .values()
        .map(|n| {
            let p = f64::from(*n) / total;
            -p * p.log2()
        })
        .sum()
}

fn token_chars(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '-' | '.')
}

fn jwt_shape(token: &str) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| p.len() >= 8) && token.starts_with("eyJ")
}

fn secret_token(token: &str) -> bool {
    if token.len() < MIN_TOKEN {
        return PREFIXES.iter().any(|p| token.starts_with(p)) && token.len() >= 16;
    }
    if PREFIXES.iter().any(|p| token.starts_with(p)) || jwt_shape(token) {
        return true;
    }
    let letters = token.bytes().any(|b| b.is_ascii_alphabetic());
    let digits = token.bytes().any(|b| b.is_ascii_digit());
    letters && digits && entropy(token) >= ENTROPY_MIN
}

pub fn scan(content: &str) -> Result<(), Finding> {
    if content.chars().any(hidden) {
        return Err(Finding::Invisible);
    }
    if content.contains("-----BEGIN") {
        return Err(Finding::PrivateKey);
    }
    for line in content.lines() {
        if line.len() > MAX_LINE {
            return Err(Finding::Blob);
        }
        if line.split(|c: char| !token_chars(c)).any(secret_token) {
            return Err(Finding::Secret);
        }
    }
    Ok(())
}
