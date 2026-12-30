use core::net::SocketAddr;
use std::path::PathBuf;

use solar_console::BindPolicy;
use solar_domain::{SolarError, SolarResult};

const DEFAULT_BIND: &str = "127.0.0.1:8181";
const DEFAULT_FRESH_MS: u64 = 300_000;
const DEFAULT_STATE: &str = "solar-state";

#[derive(Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub rp_id: String,
    pub origin: String,
    pub state_dir: PathBuf,
    pub tls_names: Vec<String>,
    pub fresh_ms: u64,
    pub os_dir: Option<PathBuf>,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> SolarResult<Self> {
        let raw = var("SOLAR_BIND").unwrap_or_else(|| DEFAULT_BIND.to_owned());
        let parsed: SocketAddr = raw
            .parse()
            .map_err(|_| SolarError::invalid("solar.error.serve.bind"))?;
        let bind = BindPolicy {
            port: parsed.port(),
            allow_public: false,
        }
        .check(parsed)?;
        let rp_id = var("SOLAR_RP_ID").unwrap_or_else(|| "localhost".to_owned());
        let origin =
            var("SOLAR_ORIGIN").unwrap_or_else(|| format!("https://{rp_id}:{}", bind.port()));
        let mut tls_names = vec![rp_id.clone(), bind.ip().to_string()];
        if let Some(extra) = var("SOLAR_TLS_NAMES") {
            tls_names.extend(
                extra
                    .split(',')
                    .map(|n| n.trim().to_owned())
                    .filter(|n| !n.is_empty()),
            );
        }
        tls_names.sort();
        tls_names.dedup();
        let fresh_ms = var("SOLAR_REAUTH_SECONDS")
            .and_then(|v| v.parse::<u64>().ok())
            .map_or(DEFAULT_FRESH_MS, |s| s.clamp(1, 3600).saturating_mul(1000));
        Ok(Self {
            bind,
            fresh_ms,
            os_dir: var("SOLAR_OS_DIR").map(PathBuf::from),
            rp_id,
            origin,
            state_dir: PathBuf::from(
                var("SOLAR_STATE_DIR").unwrap_or_else(|| DEFAULT_STATE.to_owned()),
            ),
            tls_names,
        })
    }
}
