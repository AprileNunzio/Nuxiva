use std::net::IpAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    base: u128,
    mask: u128,
    v4: bool,
}

fn widen(ip: IpAddr) -> (u128, bool) {
    match ip {
        IpAddr::V4(v4) => (u128::from(u32::from(v4)), true),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => (u128::from(u32::from(v4)), true),
            None => (u128::from(v6), false),
        },
    }
}

impl Cidr {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (host, bits) = match text.split_once('/') {
            Some((host, bits)) => (host, Some(bits.parse::<u32>().ok()?)),
            None => (text, None),
        };
        let ip: IpAddr = host.trim().parse().ok()?;
        let (value, v4) = widen(ip);
        let width: u32 = if v4 { 32 } else { 128 };
        let bits = bits.unwrap_or(width);
        if bits > width {
            return None;
        }
        let full = if v4 { u128::from(u32::MAX) } else { u128::MAX };
        let mask = full ^ full.checked_shr(bits).unwrap_or(0);
        Some(Self {
            base: value & mask,
            mask,
            v4,
        })
    }

    #[must_use]
    pub fn contains(&self, ip: IpAddr) -> bool {
        let (value, v4) = widen(ip);
        v4 == self.v4 && value & self.mask == self.base
    }
}

#[must_use]
pub fn private_ranges() -> Vec<Cidr> {
    [
        "127.0.0.0/8",
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "169.254.0.0/16",
        "100.64.0.0/10",
        "::1/128",
        "fc00::/7",
        "fe80::/10",
    ]
    .iter()
    .filter_map(|text| Cidr::parse(text))
    .collect()
}

#[must_use]
pub fn is_private(ip: IpAddr) -> bool {
    private_ranges().iter().any(|range| range.contains(ip))
}
