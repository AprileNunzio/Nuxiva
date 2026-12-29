use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use rcgen::{CertificateParams, KeyPair};
use rustls::ServerConfig;
use rustls::crypto::ring::sign::any_supported_type;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};
use time::{Duration, OffsetDateTime};

use crate::fsutil::{private, read_optional, write_atomic};

const CERT: &str = "tls-cert.pem";
const KEY: &str = "tls-key.pem";
const META: &str = "tls-meta.json";
pub const VALIDITY_DAYS: i64 = 90;
pub const RENEW_BEFORE_DAYS: u64 = 30;
const DAY_MS: u64 = 86_400_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub issued_ms: u64,
    pub not_after_ms: u64,
    pub generation: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CertInfo {
    pub generation: u64,
    pub issued_ms: u64,
    pub not_after_ms: u64,
    pub days_left: u64,
    pub expiring: bool,
}

#[derive(Debug)]
pub struct CertStore {
    dir: PathBuf,
    names: Vec<String>,
    current: RwLock<Arc<CertifiedKey>>,
    meta: Mutex<Meta>,
}

impl ResolvesServerCert for CertStore {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(
            &self.current.read().unwrap_or_else(PoisonError::into_inner),
        ))
    }
}

fn crypto(key: &'static str) -> impl Fn(rcgen::Error) -> SolarError {
    move |_| SolarError::crypto(key)
}

fn instant(ms: u64) -> SolarResult<OffsetDateTime> {
    let secs =
        i64::try_from(ms / 1000).map_err(|_| SolarError::invalid("solar.error.serve.tls_time"))?;
    OffsetDateTime::from_unix_timestamp(secs)
        .map_err(|_| SolarError::invalid("solar.error.serve.tls_time"))
}

fn generate(names: &[String], now_ms: u64) -> SolarResult<(String, String, Meta)> {
    let mut params =
        CertificateParams::new(names.to_vec()).map_err(crypto("solar.error.serve.tls_generate"))?;
    let start = instant(now_ms)?
        .checked_sub(Duration::hours(1))
        .ok_or_else(|| SolarError::invalid("solar.error.serve.tls_time"))?;
    let end = instant(now_ms)?
        .checked_add(Duration::days(VALIDITY_DAYS))
        .ok_or_else(|| SolarError::invalid("solar.error.serve.tls_time"))?;
    params.not_before = start;
    params.not_after = end;
    let pair = KeyPair::generate().map_err(crypto("solar.error.serve.tls_generate"))?;
    let cert = params
        .self_signed(&pair)
        .map_err(crypto("solar.error.serve.tls_generate"))?;
    let not_after_ms = u64::try_from(end.unix_timestamp())
        .unwrap_or_default()
        .saturating_mul(1000);
    Ok((
        cert.pem(),
        pair.serialize_pem(),
        Meta {
            issued_ms: now_ms,
            not_after_ms,
            generation: 0,
        },
    ))
}

fn certified(cert_pem: &[u8], key_pem: &[u8]) -> SolarResult<Arc<CertifiedKey>> {
    let certs = CertificateDer::pem_slice_iter(cert_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| SolarError::invalid("solar.error.serve.tls_cert"))?;
    let key = PrivateKeyDer::from_pem_slice(key_pem)
        .map_err(|_| SolarError::invalid("solar.error.serve.tls_key"))?;
    let signer =
        any_supported_type(&key).map_err(|_| SolarError::crypto("solar.error.serve.tls_cert"))?;
    Ok(Arc::new(CertifiedKey::new(certs, signer)))
}

fn persist(dir: &Path, cert: &str, key: &str, meta: &Meta) -> SolarResult<()> {
    write_atomic(dir, KEY, key.as_bytes())?;
    private(&dir.join(KEY))?;
    write_atomic(dir, CERT, cert.as_bytes())?;
    let bytes =
        serde_json::to_vec(meta).map_err(|_| SolarError::invalid("solar.error.serve.tls_meta"))?;
    write_atomic(dir, META, &bytes)
}

fn load_existing(dir: &Path, now_ms: u64) -> SolarResult<Option<(Arc<CertifiedKey>, Meta)>> {
    let (Some(cert), Some(key), Some(meta)) = (
        read_optional(&dir.join(CERT))?,
        read_optional(&dir.join(KEY))?,
        read_optional(&dir.join(META))?,
    ) else {
        return Ok(None);
    };
    let Ok(meta) = serde_json::from_slice::<Meta>(&meta) else {
        return Ok(None);
    };
    if meta.not_after_ms <= now_ms {
        return Ok(None);
    }
    Ok(Some((certified(&cert, &key)?, meta)))
}

impl CertStore {
    pub fn open(dir: &Path, names: &[String], now_ms: u64) -> SolarResult<Arc<Self>> {
        let (current, meta) = if let Some(existing) = load_existing(dir, now_ms)? {
            existing
        } else {
            let (cert, key, meta) = generate(names, now_ms)?;
            persist(dir, &cert, &key, &meta)?;
            (certified(cert.as_bytes(), key.as_bytes())?, meta)
        };
        Ok(Arc::new(Self {
            dir: dir.to_path_buf(),
            names: names.to_vec(),
            current: RwLock::new(current),
            meta: Mutex::new(meta),
        }))
    }

    pub fn rotate(&self, now_ms: u64) -> SolarResult<CertInfo> {
        let (cert, key, mut fresh) = generate(&self.names, now_ms)?;
        let new = certified(cert.as_bytes(), key.as_bytes())?;
        let mut meta = self.meta.lock().unwrap_or_else(PoisonError::into_inner);
        fresh.generation = meta.generation.saturating_add(1);
        persist(&self.dir, &cert, &key, &fresh)?;
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = new;
        *meta = fresh;
        Ok(Self::describe(&meta, now_ms))
    }

    fn describe(meta: &Meta, now_ms: u64) -> CertInfo {
        let days_left = meta.not_after_ms.saturating_sub(now_ms) / DAY_MS;
        CertInfo {
            generation: meta.generation,
            issued_ms: meta.issued_ms,
            not_after_ms: meta.not_after_ms,
            days_left,
            expiring: days_left < RENEW_BEFORE_DAYS,
        }
    }

    #[must_use]
    pub fn info(&self, now_ms: u64) -> CertInfo {
        let meta = self.meta.lock().unwrap_or_else(PoisonError::into_inner);
        Self::describe(&meta, now_ms)
    }

    #[must_use]
    pub fn leaf_der(&self) -> Vec<u8> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .cert
            .first()
            .map_or_else(Vec::new, |c| c.as_ref().to_vec())
    }
}

pub fn server_config(store: Arc<CertStore>) -> SolarResult<Arc<ServerConfig>> {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| SolarError::crypto("solar.error.serve.tls_version"))?
        .with_no_client_auth()
        .with_cert_resolver(store);
    Ok(Arc::new(config))
}
