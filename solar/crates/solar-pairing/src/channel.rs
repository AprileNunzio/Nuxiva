use solar_domain::{SolarError, SolarResult};
use solar_node::{Envelope, NodeId};

use crate::pake::{Role, SessionKey};
use crate::replay::ReplayTable;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub bytes: Vec<u8>,
    pub tag: [u8; 32],
}

#[derive(Debug)]
pub struct Channel {
    local: NodeId,
    peer: NodeId,
    send_key: [u8; 32],
    recv_key: [u8; 32],
    replay: ReplayTable,
}

fn direction_key(session: &SessionKey, from: Role) -> [u8; 32] {
    let context = match from {
        Role::Node => "nuxiva channel node->coordinator v1",
        Role::Coordinator => "nuxiva channel coordinator->node v1",
    };
    let mut hasher = blake3::Hasher::new_derive_key(context);
    hasher.update(session.bytes());
    *hasher.finalize().as_bytes()
}

impl Channel {
    #[must_use]
    pub fn new(session: &SessionKey, local_role: Role, local: NodeId, peer: NodeId) -> Self {
        let peer_role = match local_role {
            Role::Node => Role::Coordinator,
            Role::Coordinator => Role::Node,
        };
        Self {
            local,
            peer,
            send_key: direction_key(session, local_role),
            recv_key: direction_key(session, peer_role),
            replay: ReplayTable::new(),
        }
    }

    pub fn seal(&self, envelope: &Envelope) -> SolarResult<Sealed> {
        if envelope.from != self.local || envelope.to != self.peer {
            return Err(SolarError::denied("solar.error.pairing.channel_route"));
        }
        let bytes = envelope.to_cbor()?;
        let tag = *blake3::keyed_hash(&self.send_key, &bytes).as_bytes();
        Ok(Sealed { bytes, tag })
    }

    pub fn open(&mut self, sealed: &Sealed, now_ms: u64) -> SolarResult<Envelope> {
        let expected = blake3::keyed_hash(&self.recv_key, &sealed.bytes);
        if expected != blake3::Hash::from_bytes(sealed.tag) {
            return Err(SolarError::crypto("solar.error.pairing.mac"));
        }
        let envelope = Envelope::from_cbor(&sealed.bytes)?;
        if envelope.from != self.peer || envelope.to != self.local {
            return Err(SolarError::denied("solar.error.pairing.channel_route"));
        }
        envelope.validate(now_ms)?;
        self.replay.accept(&self.peer, envelope.counter)?;
        Ok(envelope)
    }
}
