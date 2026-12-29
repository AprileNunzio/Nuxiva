use std::fs;
use std::path::Path;

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, KeyPair, SanType,
};
use solar_domain::{SolarError, SolarResult};

pub const CA_FILE: &str = "ca.pem";
pub const CERT_FILE: &str = "cert.pem";
pub const KEY_FILE: &str = "key.pem";
const CA_KEY_FILE: &str = "ca.key";

fn crypto<E>(_: E) -> SolarError {
    SolarError::crypto("solar.error.services.pki")
}

fn write(path: &Path, bytes: &[u8]) -> SolarResult<()> {
    fs::write(path, bytes).map_err(|e| SolarError::io("solar.error.services.pki_write", &e))
}

pub fn init(dir: &Path, names: &[String]) -> SolarResult<()> {
    if names.is_empty() {
        return Err(SolarError::invalid("solar.error.services.pki_names"));
    }
    fs::create_dir_all(dir).map_err(|e| SolarError::io("solar.error.services.pki_write", &e))?;
    let ca_key = KeyPair::generate().map_err(crypto)?;
    let mut ca_params = CertificateParams::new(Vec::<String>::new()).map_err(crypto)?;
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    let mut ca_name = DistinguishedName::new();
    ca_name.push(DnType::CommonName, "Nuxiva Internal CA");
    ca_params.distinguished_name = ca_name;
    let ca = ca_params.self_signed(&ca_key).map_err(crypto)?;
    let leaf_key = KeyPair::generate().map_err(crypto)?;
    let mut leaf_params = CertificateParams::new(Vec::<String>::new()).map_err(crypto)?;
    for name in names {
        leaf_params
            .subject_alt_names
            .push(match name.parse::<std::net::IpAddr>() {
                Ok(ip) => SanType::IpAddress(ip),
                Err(_) => SanType::DnsName(name.clone().try_into().map_err(crypto)?),
            });
    }
    let mut leaf_name = DistinguishedName::new();
    leaf_name.push(DnType::CommonName, "Nuxiva Solar");
    leaf_params.distinguished_name = leaf_name;
    let leaf = leaf_params
        .signed_by(&leaf_key, &ca, &ca_key)
        .map_err(crypto)?;
    write(&dir.join(CA_FILE), ca.pem().as_bytes())?;
    write(&dir.join(CA_KEY_FILE), ca_key.serialize_pem().as_bytes())?;
    write(&dir.join(CERT_FILE), leaf.pem().as_bytes())?;
    write(&dir.join(KEY_FILE), leaf_key.serialize_pem().as_bytes())
}
