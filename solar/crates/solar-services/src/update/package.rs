use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solar_domain::{SolarError, SolarResult};

use crate::audit::hex;

const MAGIC: &[u8] = b"NSRP1\n";
const SIG_LEN: usize = 64;
const MAX_MANIFEST: usize = 4096;
pub const MAX_PAYLOAD: usize = 64 * 1024 * 1024;
pub const PRODUCT: &str = "nuxiva-solar-web";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub product: String,
    pub version: String,
    pub sha256: String,
    pub size: u64,
    pub created: u64,
}

fn bad() -> SolarError {
    SolarError::integrity("solar.error.services.update_package")
}

#[must_use]
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    parts.next().is_none().then_some((major, minor, patch))
}

pub fn generate_keypair() -> SolarResult<(Vec<u8>, Vec<u8>)> {
    let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .map_err(|_| SolarError::crypto("solar.error.services.update_key"))?;
    let pair = Ed25519KeyPair::from_pkcs8(document.as_ref())
        .map_err(|_| SolarError::crypto("solar.error.services.update_key"))?;
    Ok((
        document.as_ref().to_vec(),
        pair.public_key().as_ref().to_vec(),
    ))
}

pub fn build(pkcs8: &[u8], version: &str, payload: &[u8], created: u64) -> SolarResult<Vec<u8>> {
    if parse_version(version).is_none() || payload.is_empty() || payload.len() > MAX_PAYLOAD {
        return Err(bad());
    }
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8)
        .map_err(|_| SolarError::crypto("solar.error.services.update_key"))?;
    let manifest = serde_json::to_vec(&Manifest {
        product: PRODUCT.to_owned(),
        version: version.to_owned(),
        sha256: hex(Sha256::digest(payload).as_slice()),
        size: payload.len() as u64,
        created,
    })
    .map_err(|_| bad())?;
    let length = u32::try_from(manifest.len()).map_err(|_| bad())?;
    let mut out = Vec::with_capacity(
        manifest
            .len()
            .saturating_add(payload.len())
            .saturating_add(128),
    );
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&manifest);
    let signature = pair.sign(&out);
    out.extend_from_slice(signature.as_ref());
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn open<'a>(
    package: &'a [u8],
    public_key: &[u8],
    current: &str,
) -> SolarResult<(Manifest, &'a [u8])> {
    let rest = package.strip_prefix(MAGIC).ok_or_else(bad)?;
    let (length, rest) = rest.split_at_checked(4).ok_or_else(bad)?;
    let length = u32::from_be_bytes(<[u8; 4]>::try_from(length).map_err(|_| bad())?) as usize;
    if length == 0 || length > MAX_MANIFEST {
        return Err(bad());
    }
    let (manifest_bytes, rest) = rest.split_at_checked(length).ok_or_else(bad)?;
    let (signature, payload) = rest.split_at_checked(SIG_LEN).ok_or_else(bad)?;
    let signed_len = MAGIC.len().saturating_add(4).saturating_add(length);
    let signed = package.get(..signed_len).ok_or_else(bad)?;
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(signed, signature)
        .map_err(|_| SolarError::denied("solar.error.services.update_signature"))?;
    let manifest: Manifest = serde_json::from_slice(manifest_bytes).map_err(|_| bad())?;
    let offered = parse_version(&manifest.version).ok_or_else(bad)?;
    let installed = parse_version(current).ok_or_else(bad)?;
    if manifest.product != PRODUCT
        || manifest.size != payload.len() as u64
        || payload.is_empty()
        || payload.len() > MAX_PAYLOAD
        || manifest.sha256 != hex(Sha256::digest(payload).as_slice())
    {
        return Err(bad());
    }
    if offered <= installed {
        return Err(SolarError::conflict(
            "solar.error.services.update_not_newer",
        ));
    }
    Ok((manifest, payload))
}
