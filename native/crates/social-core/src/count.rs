const URL_WEIGHT: usize = 23;

fn invisible(c: char) -> bool {
    matches!(u32::from(c),
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
        | 0xFE00..=0xFE0F | 0xE0100..=0xE01EF | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F)
}

fn regional(c: char) -> bool {
    (0x1F1E6..=0x1F1FF).contains(&u32::from(c))
}

#[must_use]
pub fn graphemes(text: &str) -> usize {
    let mut count = 0usize;
    let mut joined = false;
    let mut pending_flag = false;
    for c in text.chars() {
        if c == '\u{200D}' {
            joined = true;
            continue;
        }
        if joined || invisible(c) {
            joined = false;
            continue;
        }
        if regional(c) {
            if pending_flag {
                pending_flag = false;
                continue;
            }
            pending_flag = true;
        } else {
            pending_flag = false;
        }
        count = count.saturating_add(1);
    }
    count
}

#[must_use]
pub fn is_url(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && word.len() > 10
}

fn wide(c: char) -> bool {
    matches!(u32::from(c), 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF)
}

#[must_use]
pub fn weighted(text: &str, wide_counts_double: bool) -> usize {
    let mut total = 0usize;
    for (index, piece) in text.split(' ').enumerate() {
        if index > 0 {
            total = total.saturating_add(1);
        }
        if is_url(piece) {
            total = total.saturating_add(URL_WEIGHT);
            continue;
        }
        for c in piece.chars().filter(|c| !invisible(*c) && *c != '\u{200D}') {
            total = total.saturating_add(if wide_counts_double && wide(c) { 2 } else { 1 });
        }
    }
    total
}
