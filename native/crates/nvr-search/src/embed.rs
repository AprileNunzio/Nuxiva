pub const DIM: usize = 128;
const MAX_CHARS: usize = 512;

fn fnv(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in data {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[must_use]
pub fn embed(text: &str) -> Vec<i8> {
    let mut acc = vec![0i32; DIM];
    let lowered: Vec<char> = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .take(MAX_CHARS)
        .collect();
    for window in lowered.windows(3) {
        let gram: String = window.iter().collect();
        let h = fnv(gram.as_bytes());
        let slot = usize::try_from(h)
            .unwrap_or(0)
            .checked_rem(DIM)
            .unwrap_or(0);
        let sign = if (h >> 32) & 1 == 0 { 1i32 } else { -1i32 };
        if let Some(cell) = acc.get_mut(slot) {
            *cell = cell.saturating_add(sign);
        }
    }
    let peak = acc.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    if peak == 0 {
        return vec![0; DIM];
    }
    acc.iter()
        .map(|v| {
            let scaled = v
                .saturating_mul(127)
                .checked_div(i32::try_from(peak).unwrap_or(1));
            i8::try_from(scaled.unwrap_or(0)).unwrap_or(0)
        })
        .collect()
}
