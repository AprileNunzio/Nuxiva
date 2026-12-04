const MASK: &str = "***";
const KEYWORDS: [&str; 9] = [
    "password", "passwd", "pwd", "secret", "token", "api_key", "apikey", "api-key", "bearer",
];
const PEM_BEGIN: &str = "-----BEGIN ";
const PEM_END: &str = "-----END ";

fn is_stop(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b'"' | b'\'' | b';' | b'&' | b',' | b')' | b'}')
}

fn pem_span(text: &str, from: usize) -> Option<(usize, usize)> {
    let rest = text.get(from..)?;
    let start = from.checked_add(rest.find(PEM_BEGIN)?)?;
    let header = text.get(start..)?;
    let line_end = header.find("-----\n").or_else(|| header.find("-----\r"))?;
    if !header.get(..line_end)?.contains("PRIVATE KEY") {
        return Some((start, start.saturating_add(PEM_BEGIN.len())));
    }
    let tail_from = start.checked_add(line_end)?;
    let tail = text.get(tail_from..)?;
    let end_marker = tail.find(PEM_END)?;
    let after = tail_from.checked_add(end_marker)?;
    let close = text
        .get(after..)?
        .find("-----\n")
        .or_else(|| text.get(after..).and_then(|t| t.rfind("-----")))?;
    Some((
        start,
        after.checked_add(close)?.checked_add(5)?.min(text.len()),
    ))
}

fn strip_pem(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some((start, end)) = pem_span(text, cursor) {
        let Some(block) = text.get(start..end) else {
            break;
        };
        out.push_str(text.get(cursor..start).unwrap_or_default());
        if block.contains("PRIVATE KEY") && block.contains(PEM_END) {
            out.push_str(MASK);
        } else {
            out.push_str(block);
        }
        cursor = end;
    }
    out.push_str(text.get(cursor..).unwrap_or_default());
    out
}

fn value_span(bytes: &[u8], after_keyword: usize, bearer: bool) -> Option<(usize, usize)> {
    let mut i = after_keyword;
    while bytes.get(i).is_some_and(|b| matches!(b, b'"' | b'\'')) {
        i = i.saturating_add(1);
    }
    let mut spaces = 0_usize;
    while bytes.get(i).is_some_and(|b| *b == b' ' || *b == b'\t') {
        i = i.saturating_add(1);
        spaces = spaces.saturating_add(1);
    }
    let separated = bytes.get(i).is_some_and(|b| matches!(b, b'=' | b':'));
    if separated {
        i = i.saturating_add(1);
    } else if !(bearer && spaces > 0) {
        return None;
    }
    while bytes
        .get(i)
        .is_some_and(|b| *b == b' ' || *b == b'\t' || matches!(b, b'"' | b'\''))
    {
        i = i.saturating_add(1);
    }
    let start = i;
    while bytes.get(i).is_some_and(|b| !is_stop(*b)) {
        i = i.saturating_add(1);
    }
    (i > start).then_some((start, i))
}

fn strip_assignments(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut hits: Vec<(usize, usize)> = Vec::new();
    for word in KEYWORDS {
        let mut from = 0;
        while let Some(found) = lower.get(from..).and_then(|rest| rest.find(word)) {
            let at = from.saturating_add(found);
            let after = at.saturating_add(word.len());
            if let Some(span) = value_span(bytes, after, word == "bearer") {
                hits.push(span);
            }
            from = after;
        }
    }
    hits.sort_unstable();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut cursor = 0;
    for (start, end) in hits {
        if start < cursor {
            continue;
        }
        out.extend_from_slice(bytes.get(cursor..start).unwrap_or_default());
        out.extend_from_slice(MASK.as_bytes());
        cursor = end;
    }
    out.extend_from_slice(bytes.get(cursor..).unwrap_or_default());
    String::from_utf8_lossy(&out).into_owned()
}

#[must_use]
pub fn redact(text: &str, secrets: &[&[u8]]) -> String {
    let mut current = strip_pem(text);
    for secret in secrets {
        if let Ok(plain) = std::str::from_utf8(secret) {
            if !plain.is_empty() {
                current = current.replace(plain, MASK);
            }
        }
    }
    strip_assignments(&current)
}
