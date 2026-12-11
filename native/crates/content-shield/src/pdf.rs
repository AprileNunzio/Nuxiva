use crate::report::{Finding, Severity};

fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|d| u8::try_from(d).ok())
}

fn names(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(slash) = data
        .get(at..)
        .and_then(|rest| rest.iter().position(|b| *b == b'/'))
    {
        let start = at.saturating_add(slash).saturating_add(1);
        let mut name = String::new();
        let mut cursor = start;
        while let Some(byte) = data.get(cursor).copied() {
            if byte == b'#' {
                let high = data.get(cursor.saturating_add(1)).copied().and_then(hex);
                let low = data.get(cursor.saturating_add(2)).copied().and_then(hex);
                if let (Some(high), Some(low)) = (high, low) {
                    name.push(char::from(high.saturating_mul(16).saturating_add(low)));
                    cursor = cursor.saturating_add(3);
                    continue;
                }
            }
            if byte.is_ascii_alphanumeric() {
                name.push(char::from(byte));
                cursor = cursor.saturating_add(1);
            } else {
                break;
            }
        }
        if !name.is_empty() {
            out.push(name.to_ascii_lowercase());
        }
        at = cursor.max(start);
        if out.len() > 200_000 {
            break;
        }
    }
    out
}

#[must_use]
pub fn inspect(data: &[u8]) -> Vec<Finding> {
    let found = names(data);
    let has = |key: &str| found.iter().any(|n| n == key);
    let mut out = Vec::new();
    if has("javascript") || has("js") {
        out.push(Finding::new(
            "pdf_javascript",
            Severity::High,
            "il PDF contiene JavaScript",
        ));
    }
    if has("launch") {
        out.push(Finding::new(
            "pdf_launch",
            Severity::High,
            "il PDF può avviare programmi",
        ));
    }
    if has("openaction") || has("aa") {
        out.push(Finding::new(
            "pdf_autorun",
            Severity::Medium,
            "il PDF esegue azioni all'apertura",
        ));
    }
    if has("embeddedfile") {
        out.push(Finding::new(
            "pdf_embedded_file",
            Severity::Medium,
            "il PDF nasconde altri file",
        ));
    }
    if has("richmedia") || has("xfa") {
        out.push(Finding::new(
            "pdf_active_content",
            Severity::Medium,
            "il PDF contiene contenuti attivi",
        ));
    }
    if (has("javascript") || has("js")) && (has("openaction") || has("aa")) {
        out.push(Finding::new(
            "pdf_autorun_script",
            Severity::Critical,
            "il PDF esegue uno script da solo all'apertura",
        ));
    }
    out
}
