use core::net::IpAddr;

pub const WINDOW_MS: u64 = 10 * 60 * 1000;

#[derive(Debug, Clone, Copy)]
pub struct Bootstrap {
    opened_ms: u64,
}

fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            v6.is_loopback() || v6.segments().first().is_some_and(|s| s & 0xfe00 == 0xfc00)
        }
    }
}

impl Bootstrap {
    #[must_use]
    pub const fn opened_at(opened_ms: u64) -> Self {
        Self { opened_ms }
    }

    #[must_use]
    pub const fn open(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.opened_ms) < WINDOW_MS
    }

    #[must_use]
    pub fn allows(&self, peer: &str, now_ms: u64) -> bool {
        self.open(now_ms) && peer.parse::<IpAddr>().is_ok_and(private)
    }
}
