use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::error::{PilotError, PilotResult};
use crate::sanitizer::sanitize_input;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingTicket {
    pub node_id: String,
    pub nonce: String,
    pub expires_at_epoch_ms: u64,
    pub signature: String,
}

pub fn issue_pairing_ticket(
    secret: &[u8],
    node_id: &str,
    now_epoch_ms: u64,
    ttl_ms: u64,
) -> PilotResult<PairingTicket> {
    if secret.len() < 32 {
        return Err(PilotError::CryptoFailure(String::from(
            "pairing_secret_too_short",
        )));
    }
    let clean_node = sanitize_input(node_id)?;
    let mut nonce_bytes = [0u8; 16];
    getrandom::fill(&mut nonce_bytes)
        .map_err(|_| PilotError::CryptoFailure(String::from("nonce_entropy_unavailable")))?;
    let nonce = URL_SAFE_NO_PAD.encode(nonce_bytes);
    let expires = now_epoch_ms.saturating_add(ttl_ms.max(5_000));
    let sig = sign_fields(secret, &clean_node, &nonce, expires)?;
    Ok(PairingTicket {
        node_id: clean_node,
        nonce,
        expires_at_epoch_ms: expires,
        signature: sig,
    })
}

pub fn verify_pairing_ticket(
    secret: &[u8],
    ticket: &PairingTicket,
    now_epoch_ms: u64,
) -> PilotResult<()> {
    if secret.len() < 32 {
        return Err(PilotError::CryptoFailure(String::from(
            "pairing_secret_too_short",
        )));
    }
    if now_epoch_ms > ticket.expires_at_epoch_ms {
        return Err(PilotError::PolicyDenied(String::from(
            "pairing_ticket_expired",
        )));
    }
    let expected = sign_fields(
        secret,
        &ticket.node_id,
        &ticket.nonce,
        ticket.expires_at_epoch_ms,
    )?;
    if !bool::from(expected.as_bytes().ct_eq(ticket.signature.as_bytes())) {
        return Err(PilotError::PolicyDenied(String::from(
            "pairing_signature_invalid",
        )));
    }
    Ok(())
}

fn sign_fields(
    secret: &[u8],
    node_id: &str,
    nonce: &str,
    expires_at_epoch_ms: u64,
) -> PilotResult<String> {
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|_| PilotError::CryptoFailure(String::from("hmac_init")))?;
    mac.update(b"nuxiva-qr-pair-v1:");
    mac.update(node_id.as_bytes());
    mac.update(b":");
    mac.update(nonce.as_bytes());
    mac.update(b":");
    mac.update(&expires_at_epoch_ms.to_be_bytes());
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}
