use std::path::PathBuf;
use std::process::ExitCode;

use nuxiva_dns_shield::server;

#[tokio::main]
async fn main() -> ExitCode {
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("/etc/nuxiva/dns.json"), PathBuf::from);
    match server::run(&path).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("nuxiva-dns: {error}");
            ExitCode::FAILURE
        }
    }
}
