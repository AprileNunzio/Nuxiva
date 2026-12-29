use std::sync::Arc;

use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use solar_domain::{SolarError, SolarResult};

#[allow(deprecated)]
pub fn server_config(cert_pem: &[u8], key_pem: &[u8]) -> SolarResult<Arc<ServerConfig>> {
    let chain = CertificateDer::pem_slice_iter(cert_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| SolarError::invalid("solar.error.services.tls_cert"))?;
    if chain.is_empty() {
        return Err(SolarError::invalid("solar.error.services.tls_cert"));
    }
    let key = PrivateKeyDer::from_pem_slice(key_pem)
        .map_err(|_| SolarError::invalid("solar.error.services.tls_key"))?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| SolarError::crypto("solar.error.services.tls_version"))?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|_| SolarError::crypto("solar.error.services.tls_pair"))?;
    Ok(Arc::new(config))
}
