use crate::event::BBox;

const MAX_SEGMENT: usize = 40;
const MAX_LABEL: usize = 64;
const MAX_TEXT: usize = 2000;
const MAX_MS: u64 = 4_102_444_800_000;

#[must_use]
pub fn segment(raw: &str) -> bool {
    (1..=MAX_SEGMENT).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[must_use]
pub fn optional_segment(raw: &str) -> bool {
    raw.is_empty() || segment(raw)
}

#[must_use]
pub fn label(raw: &str) -> bool {
    (1..=MAX_LABEL).contains(&raw.chars().count()) && !raw.chars().any(char::is_control)
}

#[must_use]
pub fn text(raw: &str) -> bool {
    raw.chars().count() <= MAX_TEXT && !raw.chars().any(|c| c.is_control() && c != '\n')
}

#[must_use]
pub fn unit(value: f32) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

#[must_use]
pub fn timestamp(ms: u64) -> bool {
    (1..=MAX_MS).contains(&ms)
}

#[must_use]
pub fn bbox(b: BBox) -> bool {
    [b.x, b.y, b.w, b.h].into_iter().all(unit) && b.w > 0.0 && b.h > 0.0
}
