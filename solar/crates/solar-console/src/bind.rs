use core::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use solar_domain::{SolarError, SolarResult};

pub const DEFAULT_PORT: u16 = 8080;

#[must_use]
pub const fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || o[0] == 10
                || (o[0] == 172 && o[1] >= 16 && o[1] <= 31)
                || (o[0] == 192 && o[1] == 168)
                || (o[0] == 100 && o[1] >= 64 && o[1] <= 127)
        }
        IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindPolicy {
    pub port: u16,
    pub allow_public: bool,
}

impl Default for BindPolicy {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            allow_public: false,
        }
    }
}

impl BindPolicy {
    pub fn check(self, addr: SocketAddr) -> SolarResult<SocketAddr> {
        let unspecified = addr.ip() == IpAddr::V4(Ipv4Addr::UNSPECIFIED)
            || addr.ip() == IpAddr::V6(Ipv6Addr::UNSPECIFIED);
        if unspecified && !self.allow_public {
            return Err(SolarError::denied("solar.error.console.bind_all"));
        }
        if !is_private_ip(addr.ip()) && !self.allow_public {
            return Err(SolarError::denied("solar.error.console.bind_public"));
        }
        if addr.port() == 0 {
            return Err(SolarError::invalid("solar.error.console.port"));
        }
        Ok(addr)
    }
}
