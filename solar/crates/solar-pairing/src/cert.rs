use std::collections::BTreeSet;

use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::{CapabilityId, NodeId, signing};

use crate::revocation::RevocationStore;

const DOMAIN: &str = "nuxiva.cert.v1";
const RENEW_DOMAIN: &str = "nuxiva.renew.v1";
pub const MAX_VALIDITY_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const MAX_SCOPES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeCertificate {
    pub serial: u64,
    pub node: NodeId,
    pub node_key: [u8; 32],
    pub not_before_ms: u64,
    pub not_after_ms: u64,
    pub scopes: BTreeSet<CapabilityId>,
    pub signature: [u8; 64],
}

impl NodeCertificate {
    fn payload(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&self.serial.to_le_bytes());
        out.extend_from_slice(self.node.as_bytes());
        out.extend_from_slice(&self.node_key);
        out.extend_from_slice(&self.not_before_ms.to_le_bytes());
        out.extend_from_slice(&self.not_after_ms.to_le_bytes());
        for scope in &self.scopes {
            out.push(0);
            out.extend_from_slice(scope.as_str().as_bytes());
        }
        out
    }

    pub fn issue(
        authority: &SigningKey,
        serial: u64,
        node_key: &VerifyingKey,
        scopes: BTreeSet<CapabilityId>,
        now_ms: u64,
        validity_ms: u64,
    ) -> SolarResult<Self> {
        if validity_ms == 0 || validity_ms > MAX_VALIDITY_MS || scopes.len() > MAX_SCOPES {
            return Err(SolarError::invalid("solar.error.pairing.cert_terms"));
        }
        let mut cert = Self {
            serial,
            node: NodeId::from_public_key(node_key.as_bytes()),
            node_key: node_key.to_bytes(),
            not_before_ms: now_ms,
            not_after_ms: now_ms.saturating_add(validity_ms),
            scopes,
            signature: [0; 64],
        };
        cert.signature = signing::sign(DOMAIN, authority, &cert.payload());
        Ok(cert)
    }

    pub fn verify(
        &self,
        authority: &VerifyingKey,
        now_ms: u64,
        revocations: &RevocationStore,
    ) -> SolarResult<()> {
        signing::verify(DOMAIN, authority, &self.payload(), &self.signature)?;
        if now_ms < self.not_before_ms || now_ms > self.not_after_ms {
            return Err(SolarError::denied("solar.error.pairing.cert_expired"));
        }
        if self.not_after_ms.saturating_sub(self.not_before_ms) > MAX_VALIDITY_MS {
            return Err(SolarError::invalid("solar.error.pairing.cert_terms"));
        }
        if self.node != NodeId::from_public_key(&self.node_key) {
            return Err(SolarError::integrity("solar.error.node.id_mismatch"));
        }
        if revocations.is_revoked(self.serial, &self.node) {
            return Err(SolarError::denied("solar.error.pairing.revoked"));
        }
        Ok(())
    }

    #[must_use]
    pub fn allows(&self, capability: &CapabilityId) -> bool {
        self.scopes.contains(capability)
    }

    pub fn renew(
        &self,
        authority: &SigningKey,
        request: &RenewalRequest,
        revocations: &RevocationStore,
    ) -> SolarResult<Self> {
        self.verify(&authority.verifying_key(), request.now_ms, revocations)?;
        let node_key = VerifyingKey::from_bytes(&self.node_key)
            .map_err(|_| SolarError::crypto("solar.error.node.public_key"))?;
        signing::verify(
            RENEW_DOMAIN,
            &node_key,
            &renewal_payload(self.serial, &request.challenge),
            &request.proof,
        )?;
        Self::issue(
            authority,
            request.new_serial,
            &node_key,
            self.scopes.clone(),
            request.now_ms,
            request.validity_ms,
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RenewalRequest {
    pub new_serial: u64,
    pub challenge: [u8; 32],
    pub proof: [u8; 64],
    pub now_ms: u64,
    pub validity_ms: u64,
}

fn renewal_payload(serial: u64, challenge: &[u8; 32]) -> Vec<u8> {
    let mut out = serial.to_le_bytes().to_vec();
    out.extend_from_slice(challenge);
    out
}

#[must_use]
pub fn renewal_proof(node: &SigningKey, serial: u64, challenge: &[u8; 32]) -> [u8; 64] {
    signing::sign(RENEW_DOMAIN, node, &renewal_payload(serial, challenge))
}
