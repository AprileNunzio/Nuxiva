const MAX_COMMENT: usize = 280;

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_' | '/' | '@' | '\\' | '%')
}

fn looks_personal(token: &str) -> bool {
    let digits = token.chars().filter(char::is_ascii_digit).count();
    let dots = token.matches('.').count();
    let colons = token.matches(':').count();
    token.contains('@')
        || token.contains("://")
        || token.starts_with("www.")
        || token.contains('\\')
        || token.starts_with('/')
        || (digits >= 4 && dots >= 3)
        || (colons >= 5)
        || (digits >= 6)
        || (token.len() >= 12 && digits >= 3 && token.chars().any(|c| c.is_ascii_alphabetic()))
}

#[must_use]
pub fn contains_personal(text: &str) -> bool {
    text.split(|c: char| !is_token_char(c)).any(looks_personal)
}

#[must_use]
pub fn scrub(text: &str) -> String {
    let mut out = String::new();
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if !token.is_empty() {
            if looks_personal(token) {
                out.push_str("[x]");
            } else {
                out.push_str(token);
            }
            token.clear();
        }
    };
    for c in text.chars() {
        if is_token_char(c) {
            token.push(c);
        } else {
            flush(&mut token, &mut out);
            if !c.is_control() {
                out.push(c);
            }
        }
    }
    flush(&mut token, &mut out);
    out.chars().take(MAX_COMMENT).collect()
}
