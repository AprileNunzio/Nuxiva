use std::io::BufRead;
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use solar_console::BindPolicy;
use solar_domain::{SolarError, SolarResult};
use solar_services::{
    AccountStore, AuditLog, CA_FILE, CERT_FILE, KEY_FILE, LinkStore, ServiceId, ServiceKeys,
    WebApp, data_dir, init_pki, key_from_hex, load_or_create, serve, server_config, spec_of,
};
use solar_system::{OsEntropy, SystemClock};

mod update_cli;

const DEFAULT_BIND: &str = "127.0.0.1:8081";

fn tls_paths(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let tls = dir.join("tls");
    let cert = std::env::var_os("NUXIVA_SOLAR_WEB_CERT")
        .map_or_else(|| tls.join(CERT_FILE), std::path::PathBuf::from);
    let key = std::env::var_os("NUXIVA_SOLAR_WEB_KEY")
        .map_or_else(|| tls.join(KEY_FILE), std::path::PathBuf::from);
    (cert, key)
}

fn read(path: &Path) -> SolarResult<Vec<u8>> {
    std::fs::read(path).map_err(|e| SolarError::io("solar.error.services.tls_read", &e))
}

fn allowed_hosts(addr: SocketAddr) -> Vec<String> {
    let mut hosts = vec![
        addr.ip().to_string(),
        "localhost".to_owned(),
        "127.0.0.1".to_owned(),
    ];
    if let Ok(extra) = std::env::var("NUXIVA_SOLAR_WEB_NAMES") {
        hosts.extend(
            extra
                .split(',')
                .map(|name| name.trim().to_ascii_lowercase())
                .filter(|name| !name.is_empty()),
        );
    }
    hosts
}

fn link_key() -> SolarResult<Option<[u8; 32]>> {
    let Some(path) = std::env::var_os("NUXIVA_SOLAR_WEB_LINK_KEY") else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(path)
        .map_err(|e| SolarError::io("solar.error.services.link_key", &e))?;
    key_from_hex(&text).map(Some)
}

fn run_serve() -> SolarResult<()> {
    let spec = spec_of(ServiceId::Solar);
    let dir = data_dir(spec)?;
    let bind = std::env::var("NUXIVA_SOLAR_WEB_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_owned());
    let addr = bind
        .parse::<SocketAddr>()
        .map_err(|_| SolarError::invalid("solar.error.services.bind"))?;
    let addr = BindPolicy {
        port: spec.port,
        allow_public: false,
    }
    .check(addr)?;
    if addr.port() != spec.port {
        return Err(SolarError::invalid("solar.error.services.port"));
    }
    let (cert, key) = tls_paths(&dir);
    let config = server_config(&read(&cert)?, &read(&key)?)?;
    let master = load_or_create(&dir.join("master.key"), &OsEntropy)?;
    let keys = ServiceKeys::derive(spec, &master);
    let accounts = AccountStore::open(&dir, &OsEntropy)?;
    let mut web = WebApp::new(
        spec,
        &keys,
        accounts,
        Arc::new(SystemClock),
        Arc::new(OsEntropy),
    )
    .with_hosts(allowed_hosts(addr))
    .with_audit(AuditLog::open(&dir, keys.audit)?);
    if let Some(link) = link_key()? {
        web = web.with_handoff(link, LinkStore::open(&dir)?);
    }
    web = web
        .with_backup(dir.clone(), &keys)
        .ok_or(SolarError::crypto("solar.error.services.backup"))?;
    let app = Arc::new(Mutex::new(web));
    let listener =
        TcpListener::bind(addr).map_err(|e| SolarError::io("solar.error.services.listen", &e))?;
    eprintln!("solar.web.listening https://{addr}");
    let on_error: Arc<dyn Fn(&SolarError) + Send + Sync> =
        Arc::new(|error| eprintln!("{}", error.key()));
    serve(&listener, &config, &app, &on_error)
}

fn run_set_password(user: &str) -> SolarResult<()> {
    let dir = data_dir(spec_of(ServiceId::Solar))?;
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| SolarError::io("solar.error.services.stdin", &e))?;
    let mut store = AccountStore::open(&dir, &OsEntropy)?;
    store.set_password(user, line.trim_end_matches(['\r', '\n']), &OsEntropy)
}

fn run_init_tls(names: &[String]) -> SolarResult<()> {
    let dir = data_dir(spec_of(ServiceId::Solar))?.join("tls");
    init_pki(&dir, names)?;
    eprintln!("solar.web.ca {}", dir.join(CA_FILE).display());
    Ok(())
}

fn run() -> SolarResult<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("serve") => run_serve(),
        Some("set-password") => match args.get(1) {
            Some(user) => run_set_password(user),
            None => Err(SolarError::invalid("solar.error.services.usage")),
        },
        Some("init-tls") => run_init_tls(args.get(1..).unwrap_or_default()),
        Some("keygen") => match (args.get(1), args.get(2)) {
            (Some(private), Some(public)) => update_cli::keygen(private, public),
            _ => Err(SolarError::invalid("solar.error.services.usage")),
        },
        Some("sign-package") => match (args.get(1), args.get(2), args.get(3), args.get(4)) {
            (Some(key), Some(version), Some(binary), Some(out)) => {
                update_cli::sign_package(key, version, binary, out)
            }
            _ => Err(SolarError::invalid("solar.error.services.usage")),
        },
        Some("apply-inbox") => update_cli::apply_inbox(),
        Some("rollback") => update_cli::manual_rollback(),
        Some("version") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(_) => Err(SolarError::invalid("solar.error.services.usage")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", error.key());
            ExitCode::FAILURE
        }
    }
}
