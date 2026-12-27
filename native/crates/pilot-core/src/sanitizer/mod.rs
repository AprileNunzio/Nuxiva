use unicode_normalization::UnicodeNormalization;

use crate::error::{PilotError, PilotResult};

const MAX_INPUT_BYTES: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrubReport {
    pub sanitized_text: String,
    pub redacted_count: u32,
}

pub fn sanitize_input(raw: &str) -> PilotResult<String> {
    if raw.len() > MAX_INPUT_BYTES {
        return Err(PilotError::InvalidInput(String::from(
            "input_exceeds_max_bytes",
        )));
    }
    let normalized: String = raw
        .nfkc()
        .filter(|ch| !ch.is_control() || *ch == '\n' || *ch == '\t')
        .collect();
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Err(PilotError::InvalidInput(String::from("empty_input")));
    }
    Ok(trimmed.to_owned())
}

#[must_use]
pub fn scrub_pii(input: &str) -> ScrubReport {
    let mut count: u32 = 0;
    let mut out = String::with_capacity(input.len());

    for (idx, token) in input.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        if is_secret_token(token) {
            out.push_str("[REDACTED_KEY]");
            count = count.saturating_add(1);
        } else if is_card_number(token) {
            out.push_str("[REDACTED_CARD]");
            count = count.saturating_add(1);
        } else if is_otp_code(token) {
            out.push_str("[REDACTED_OTP]");
            count = count.saturating_add(1);
        } else {
            out.push_str(token);
        }
    }

    ScrubReport {
        sanitized_text: out,
        redacted_count: count,
    }
}

fn strip_punctuation(token: &str) -> &str {
    token.trim_matches(|c: char| {
        matches!(
            c,
            ',' | '.' | ';' | ':' | '"' | '\'' | '(' | ')' | '[' | ']'
        )
    })
}

fn is_secret_token(raw: &str) -> bool {
    let clean = strip_punctuation(raw);
    let prefixes = [
        "sk-", "nvapi-", "ghp_", "gho_", "AIza", "xoxb-", "xoxp-", "eyJ",
    ];
    if prefixes.iter().any(|p| clean.starts_with(p)) && clean.len() >= 16 {
        return true;
    }
    clean.eq_ignore_ascii_case("bearer")
}

fn is_card_number(raw: &str) -> bool {
    let digits: Vec<u32> = raw
        .chars()
        .filter(char::is_ascii_digit)
        .filter_map(|c| c.to_digit(10))
        .collect();
    if digits.len() < 13 || digits.len() > 19 {
        return false;
    }
    luhn_valid(&digits)
}

fn luhn_valid(digits: &[u32]) -> bool {
    let mut sum: u32 = 0;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut val = d;
        if double {
            val = val.saturating_mul(2);
            if val > 9 {
                val = val.saturating_sub(9);
            }
        }
        sum = sum.saturating_add(val);
        double = !double;
    }
    sum.checked_rem(10) == Some(0)
}

fn is_otp_code(raw: &str) -> bool {
    let clean = strip_punctuation(raw);
    let len = clean.len();
    (len == 6 || len == 8) && clean.chars().all(|c| c.is_ascii_digit())
}
