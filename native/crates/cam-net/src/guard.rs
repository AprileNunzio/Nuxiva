use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};

use nuxiva_cam_proto::{AccessRequest, CamError, CamResult};

use crate::cidr::Cidr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub ip: IpAddr,
    pub port: u16,
}

impl Target {
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        SocketAddr::new(self.ip, self.port)
    }

    #[must_use]
    pub fn with_port(&self, port: u16) -> Self {
        Self { ip: self.ip, port }
    }
}

#[derive(Debug, Clone)]
pub struct Guard {
    allowed: Vec<Cidr>,
    own: Vec<IpAddr>,
    box_ports: Vec<u16>,
    loopback: bool,
}

fn forbidden(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_unspecified()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.octets().first() == Some(&0)
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| forbidden(IpAddr::V4(v4)))
                || (v6.segments().first().is_some_and(|s| s & 0xffc0 == 0xfe80))
        }
    }
}

impl Guard {
    pub fn from_request(request: &AccessRequest) -> CamResult<Self> {
        let mut allowed = Vec::new();
        for text in &request.networks {
            allowed.push(Cidr::parse(text)?);
        }
        if allowed.is_empty() {
            allowed = Cidr::private_ranges();
        }
        let mut own = Vec::new();
        for text in &request.own_addrs {
            own.push(text.parse::<IpAddr>().map_err(|_| CamError::InvalidInput)?);
        }
        Ok(Self {
            allowed,
            own,
            box_ports: vec![80, 443, 8080],
            loopback: false,
        })
    }

    pub fn check_ip(&self, ip: IpAddr) -> CamResult<()> {
        if self.loopback && ip.is_loopback() {
            return Ok(());
        }
        if forbidden(ip) || self.own.contains(&ip) {
            return Err(CamError::NetDenied);
        }
        if self.allowed.iter().any(|net| net.contains(ip)) {
            Ok(())
        } else {
            Err(CamError::NetDenied)
        }
    }

    #[cfg(feature = "loopback-tests")]
    #[must_use]
    pub fn loopback_tests() -> Self {
        Self {
            allowed: Cidr::private_ranges(),
            own: Vec::new(),
            box_ports: Vec::new(),
            loopback: true,
        }
    }

    pub fn check_port(&self, ip: IpAddr, port: u16) -> CamResult<()> {
        let local = ip == IpAddr::V4(Ipv4Addr::LOCALHOST);
        if port == 0 || (local && self.box_ports.contains(&port)) {
            Err(CamError::NetDenied)
        } else {
            Ok(())
        }
    }

    pub fn resolve(&self, host: &str, port: u16) -> CamResult<Target> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            self.check_ip(ip)?;
            return Ok(Target { ip, port });
        }
        let found: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|_| CamError::NetUnreachable)?
            .collect();
        if found.is_empty() {
            return Err(CamError::NetUnreachable);
        }
        for addr in &found {
            self.check_ip(addr.ip())?;
        }
        let first = found.first().ok_or(CamError::NetUnreachable)?;
        Ok(Target {
            ip: first.ip(),
            port,
        })
    }

    pub fn recheck_uri_host(&self, uri_host: &str, expected: IpAddr) -> CamResult<IpAddr> {
        let ip: IpAddr = uri_host.parse().map_err(|_| CamError::NetDenied)?;
        self.check_ip(ip)?;
        if ip == expected {
            Ok(ip)
        } else {
            Err(CamError::NetDenied)
        }
    }
}
