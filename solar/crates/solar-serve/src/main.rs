#![forbid(unsafe_code)]

mod apps;
mod apps_routes;
mod assets;
mod audit_store;
mod auth_ext;
mod backup;
mod board;
mod config;
mod fsutil;
mod listen;
mod live;
mod local_node;
mod metrics;
mod nodes;
mod ops_routes;
mod os_mode;
mod os_routes;
mod services;
mod shared;
mod state;
mod sysinfo;
mod tls;
mod users_routes;
mod webauthn_routes;

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests;

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod ext_tests;

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod enterprise_tests;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod fuzz_tests;

use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use solar_console::{AdminAuth, AdminConsole, AttemptLimiter, Console, CsrfGuard};
use solar_domain::{Clock, Entropy, SolarError, SolarResult};
use solar_system::{OsEntropy, SystemClock};
use solar_webauthn::{RelyingParty, WebAuthn};

use crate::assets::WebAssets;
use crate::auth_ext::AuthExt;
use crate::board::BoardSource;
use crate::config::Config;
use crate::live::Live;
use crate::nodes::LocalNode;
use crate::shared::Shared;

const RATE_LIMIT_HITS: u32 = 900;
const RATE_LIMIT_WINDOW_MS: u64 = 60_000;

#[derive(Debug)]
pub struct Built {
    pub shared: Shared,
    pub certs: Arc<tls::CertStore>,
    pub audit: audit_store::SharedAudit,
}

fn build(config: &Config) -> SolarResult<Built> {
    let mut key = [0u8; 32];
    OsEntropy.fill(&mut key)?;
    state::ensure_dir(&config.state_dir)?;
    let credentials = state::load_credentials(&config.state_dir)?;
    let webauthn = WebAuthn::new(
        RelyingParty {
            id: config.rp_id.clone(),
            origin: config.origin.clone(),
            name: "Nuxiva Solar".to_owned(),
        },
        credentials,
    );
    let apps = apps::boot(&OsEntropy)?;
    apps::load(&config.state_dir, &apps)?;
    let now = SystemClock.now_ms();
    let audit = Arc::new(Mutex::new(audit_store::AuditLog::open(
        &config.state_dir,
        &OsEntropy,
    )?));
    let metrics = Arc::new(metrics::Metrics::new(now));
    let certs = tls::CertStore::open(&config.state_dir, &config.tls_names, now)?;
    let services = services::Services {
        audit: Arc::clone(&audit),
        metrics: Arc::clone(&metrics),
        certs: Arc::clone(&certs),
    };
    let console = AdminConsole {
        inner: Console {
            csrf: CsrfGuard::new(key),
            limiter: AttemptLimiter::new(RATE_LIMIT_HITS, RATE_LIMIT_WINDOW_MS),
            origins: vec![config.origin.clone()],
        },
        auth: AdminAuth::new(),
        nodes: Box::new(LocalNode::detect()),
        widgets: Box::new(BoardSource {
            board: solar_widgets::default_board()?,
            live: Live::boot(&OsEntropy, SystemClock.now_ms())?,
            apps: Arc::clone(&apps),
        }),
        assets: match &config.os_dir {
            Some(dir) => Box::new(os_mode::OsAssets::open(dir)?),
            None => Box::new(WebAssets),
        },
        entropy: Box::new(OsEntropy),
        ext: Box::new({
            let mut ext = AuthExt::new(
                webauthn,
                state::load_accounts(&config.state_dir)?,
                Arc::new(OsEntropy),
                config.state_dir.clone(),
                apps,
                services,
                now,
            );
            ext.fresh_ms = config.fresh_ms;
            if config.os_dir.is_some() {
                ext.os = Some(os_mode::api(&config.state_dir)?);
            }
            ext
        }),
    };
    Ok(Built {
        shared: Shared(Arc::new(Mutex::new(console)), metrics),
        certs,
        audit,
    })
}

fn spawn_renewal(built: &Built) {
    let certs = Arc::clone(&built.certs);
    let audit = Arc::clone(&built.audit);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(3600));
            let now = SystemClock.now_ms();
            if !certs.info(now).expiring {
                continue;
            }
            match certs.rotate(now) {
                Ok(info) => audit_store::lock(&audit).record(
                    now,
                    "system",
                    "tls.auto_rotate",
                    &info.generation.to_string(),
                ),
                Err(e) => eprintln!("{}", e.key()),
            }
        }
    });
}

fn run() -> SolarResult<()> {
    let config = Config::from_env()?;
    let built = build(&config)?;
    spawn_renewal(&built);
    let shared = built.shared;
    let tls = tls::server_config(built.certs)?;
    let listener = TcpListener::bind(config.bind)
        .map_err(|e| SolarError::io("solar.error.serve.bind_io", &e))?;
    eprintln!("solar.serve.listening {} {}", config.bind, config.origin);
    listen::forever(&listener, &shared, &tls)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e.key());
            ExitCode::FAILURE
        }
    }
}
