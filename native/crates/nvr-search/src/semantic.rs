#[must_use]
pub fn cosine_permille(a: &[i8], b: &[i8]) -> i32 {
    if a.len() != b.len() || a.is_empty() {
        return 0;
    }
    let mut dot = 0i64;
    let mut na = 0i64;
    let mut nb = 0i64;
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (i64::from(*x), i64::from(*y));
        dot = dot.saturating_add(x.saturating_mul(y));
        na = na.saturating_add(x.saturating_mul(x));
        nb = nb.saturating_add(y.saturating_mul(y));
    }
    let denom = isqrt(na.saturating_mul(nb));
    dot.saturating_mul(1000)
        .checked_div(denom)
        .map_or(0, |v| i32::try_from(v).unwrap_or(0))
}

fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut low = 0i64;
    let mut high = n.min(3_037_000_499);
    while low < high {
        let mid = low
            .saturating_add(high)
            .saturating_add(1)
            .checked_div(2)
            .unwrap_or(low);
        if mid.saturating_mul(mid) <= n {
            low = mid;
        } else {
            high = mid.saturating_sub(1);
        }
    }
    low
}
