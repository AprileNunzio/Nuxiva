use solar_domain::{SolarError, SolarResult};

const DIGITS: &[u8; 16] = b"0123456789abcdef";

#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        for nibble in [byte >> 4, byte & 0x0f] {
            out.push(char::from(
                DIGITS.get(usize::from(nibble)).copied().unwrap_or(b'0'),
            ));
        }
    }
    out
}

fn nibble(c: u8) -> SolarResult<u8> {
    match c {
        b'0'..=b'9' => Ok(c.saturating_sub(b'0')),
        b'a'..=b'f' => Ok(c.saturating_sub(b'a').saturating_add(10)),
        _ => Err(SolarError::invalid("solar.error.node.hex")),
    }
}

pub fn decode(raw: &str) -> SolarResult<Vec<u8>> {
    let bytes = raw.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(SolarError::invalid("solar.error.node.hex"));
    }
    bytes
        .chunks_exact(2)
        .map(|pair| match pair {
            [high, low] => Ok((nibble(*high)? << 4) | nibble(*low)?),
            _ => Err(SolarError::invalid("solar.error.node.hex")),
        })
        .collect()
}

pub fn decode_array<const N: usize>(raw: &str) -> SolarResult<[u8; N]> {
    decode(raw)?
        .try_into()
        .map_err(|_| SolarError::invalid("solar.error.node.hex_length"))
}
