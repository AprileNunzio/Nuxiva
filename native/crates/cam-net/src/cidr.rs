use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use nuxiva_cam_proto::{CamError, CamResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    base: IpAddr,
    prefix: u8,
}

fn mask_v4(prefix: u8) -> u32 {
    u32::MAX
        .checked_shl(32_u32.saturating_sub(u32::from(prefix)))
        .unwrap_or(0)
}

fn mask_v6(prefix: u8) -> u128 {
    u128::MAX
        .checked_shl(128_u32.saturating_sub(u32::from(prefix)))
        .unwrap_or(0)
}

impl Cidr {
    pub fn parse(text: &str) -> CamResult<Self> {
        let (addr, prefix) = text.split_once('/').ok_or(CamError::InvalidInput)?;
        let base: IpAddr = addr.parse().map_err(|_| CamError::InvalidInput)?;
        let prefix: u8 = prefix.parse().map_err(|_| CamError::InvalidInput)?;
        let limit = if base.is_ipv4() { 32 } else { 128 };
        if prefix > limit {
            return Err(CamError::InvalidInput);
        }
        Ok(Self { base, prefix })
    }

    #[must_use]
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.base, ip) {
            (IpAddr::V4(base), IpAddr::V4(ip)) => {
                let mask = mask_v4(self.prefix);
                u32::from(base) & mask == u32::from(ip) & mask
            }
            (IpAddr::V6(base), IpAddr::V6(ip)) => {
                let mask = mask_v6(self.prefix);
                u128::from(base) & mask == u128::from(ip) & mask
            }
            _ => false,
        }
    }

    #[must_use]
    pub fn private_ranges() -> Vec<Self> {
        [
            (Ipv4Addr::new(10, 0, 0, 0), 8),
            (Ipv4Addr::new(172, 16, 0, 0), 12),
            (Ipv4Addr::new(192, 168, 0, 0), 16),
        ]
        .into_iter()
        .map(|(addr, prefix)| Self {
            base: IpAddr::V4(addr),
            prefix,
        })
        .chain(std::iter::once(Self {
            base: IpAddr::V6(Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0)),
            prefix: 7,
        }))
        .collect()
    }
}
