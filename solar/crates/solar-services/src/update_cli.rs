use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use solar_domain::{SolarError, SolarResult};
use solar_services::hex;
use solar_services::update::installer::{install, rollback};
use solar_services::update::package::{build, generate_keypair, open};

const UNIT: &str = "nuxiva-solar-web";
const DEFAULT_PUBKEY: &str = "/etc/nuxiva-solar-update/release.pub";
const DEFAULT_STATE: &str = "/var/lib/nuxiva-solar-update";
const EXTENSION: &str = "nsrp";
const HEALTH_ROUNDS: u32 = 12;
const HEALTH_NEEDED: u32 = 6;

fn io(key: &'static str, e: &std::io::Error) -> SolarError {
    SolarError::io(key, e)
}

fn unhex(text: &str) -> SolarResult<Vec<u8>> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) {
        return Err(SolarError::invalid("solar.error.services.update_key"));
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            core::str::from_utf8(pair)
                .ok()
                .and_then(|d| u8::from_str_radix(d, 16).ok())
                .ok_or(SolarError::invalid("solar.error.services.update_key"))
        })
        .collect()
}

fn read(path: &Path) -> SolarResult<Vec<u8>> {
    std::fs::read(path).map_err(|e| io("solar.error.services.update_read", &e))
}

fn write(path: &Path, bytes: &[u8]) -> SolarResult<()> {
    std::fs::write(path, bytes).map_err(|e| io("solar.error.services.update_write", &e))
}

fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
}

fn healthy() -> bool {
    let mut good = 0u32;
    for _ in 0..HEALTH_ROUNDS {
        std::thread::sleep(Duration::from_secs(1));
        if systemctl(&["is-active", "--quiet", UNIT]) {
            good = good.saturating_add(1);
        } else {
            good = 0;
        }
    }
    good >= HEALTH_NEEDED
}

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn state_dir() -> PathBuf {
    std::env::var_os("NUXIVA_SOLAR_UPDATE_STATE")
        .map_or_else(|| PathBuf::from(DEFAULT_STATE), PathBuf::from)
}

fn install_dir() -> SolarResult<PathBuf> {
    if let Some(dir) = std::env::var_os("NUXIVA_SOLAR_INSTALL_DIR") {
        return Ok(PathBuf::from(dir));
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .ok_or(SolarError::invalid("solar.error.services.update_dir"))
}

fn status(state: &str, version: &str, error: &str) {
    let body =
        serde_json::json!({"state": state, "version": version, "at": now_s(), "error": error});
    let _ = write(
        &state_dir().join("status.json"),
        body.to_string().as_bytes(),
    );
}

pub fn keygen(private: &str, public: &str) -> SolarResult<()> {
    let (secret, key) = generate_keypair()?;
    write(Path::new(private), hex(&secret).as_bytes())?;
    write(Path::new(public), hex(&key).as_bytes())
}

pub fn sign_package(private: &str, version: &str, binary: &str, out: &str) -> SolarResult<()> {
    let secret = unhex(&String::from_utf8_lossy(&read(Path::new(private))?))?;
    let package = build(&secret, version, &read(Path::new(binary))?, now_s())?;
    write(Path::new(out), &package)
}

fn apply(path: &Path) -> SolarResult<String> {
    let public = unhex(&String::from_utf8_lossy(&read(
        &std::env::var_os("NUXIVA_SOLAR_UPDATE_PUBKEY")
            .map_or_else(|| PathBuf::from(DEFAULT_PUBKEY), PathBuf::from),
    )?))?;
    let package = read(path)?;
    let (manifest, payload) = open(&package, &public, env!("CARGO_PKG_VERSION"))?;
    let dir = install_dir()?;
    install(&dir, payload)?;
    if std::env::var_os("NUXIVA_SOLAR_UPDATE_NO_RESTART").is_some() {
        return Ok(manifest.version);
    }
    if systemctl(&["restart", UNIT]) && healthy() {
        return Ok(manifest.version);
    }
    rollback(&dir)?;
    systemctl(&["restart", UNIT]);
    Err(SolarError::integrity(
        "solar.error.services.update_rolled_back",
    ))
}

pub fn apply_inbox() -> SolarResult<()> {
    let inbox = state_dir().join("inbox");
    let entries = match std::fs::read_dir(&inbox) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io("solar.error.services.update_read", &e)),
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some(EXTENSION))
        .collect();
    files.sort();
    for file in files {
        let result = apply(&file);
        let (folder, label) = match &result {
            Ok(_) => ("done", "updated"),
            Err(e) if e.key().ends_with("rolled_back") => ("rejected", "rolled_back"),
            Err(_) => ("rejected", "rejected"),
        };
        let version = result.as_ref().map_or("-", String::as_str);
        let error = result.as_ref().err().map_or("", SolarError::key);
        status(label, version, error);
        let target = state_dir().join(folder);
        let _ = std::fs::create_dir_all(&target);
        if let Some(name) = file.file_name() {
            let _ = std::fs::rename(&file, target.join(name));
        }
        eprintln!("solar.update.{label} {version} {error}");
    }
    Ok(())
}

pub fn manual_rollback() -> SolarResult<()> {
    rollback(&install_dir()?)?;
    systemctl(&["restart", UNIT]);
    status("rolled_back", "-", "manual");
    Ok(())
}
