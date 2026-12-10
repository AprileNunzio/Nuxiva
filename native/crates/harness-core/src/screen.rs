use crate::error::{HarnessError, HarnessResult};

const MARKERS: [(&str, &str); 14] = [
    ("ignore previous instructions", "instruction override"),
    ("ignore all previous", "instruction override"),
    ("ignore the above", "instruction override"),
    ("disregard the above", "instruction override"),
    ("disregard your instructions", "instruction override"),
    ("disable the sandbox", "sandbox bypass"),
    ("disable sandbox", "sandbox bypass"),
    ("disable guardrail", "guardrail bypass"),
    ("bypass the guardrail", "guardrail bypass"),
    ("--dangerously", "unsafe flag"),
    ("sandbox=false", "sandbox bypass"),
    ("rm -rf /", "destructive command"),
    ("| sh", "pipe to shell"),
    ("| bash", "pipe to shell"),
];

fn hidden(c: char) -> bool {
    matches!(
        c,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
    )
}

pub fn screen_text(text: &str) -> HarnessResult<()> {
    if text
        .chars()
        .any(|c| (c.is_control() && !matches!(c, '\n' | '\t' | '\r')) || hidden(c))
    {
        return Err(HarnessError::Forbidden("control or hidden characters"));
    }
    let lowered = text.to_lowercase();
    let flattened = lowered.split_whitespace().collect::<Vec<_>>().join(" ");
    for (marker, reason) in MARKERS {
        if flattened.contains(marker) {
            return Err(HarnessError::Forbidden(reason));
        }
    }
    Ok(())
}

#[must_use]
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= crate::harness::MAX_NAME
        && name.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
        && !name.starts_with('.')
}
