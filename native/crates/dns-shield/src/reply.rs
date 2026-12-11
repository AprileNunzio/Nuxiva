use std::net::{Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};

use crate::wire::{HEADER_LEN, Query, TYPE_A, TYPE_AAAA, u16_at};

pub const NOERROR: u8 = 0;
pub const FORMERR: u8 = 1;
pub const SERVFAIL: u8 = 2;
pub const NXDOMAIN: u8 = 3;
pub const REFUSED: u8 = 5;

const FLAG_QR: u16 = 0x8000;
const FLAG_RD: u16 = 0x0100;
const FLAG_RA: u16 = 0x0080;
const FLAG_TC: u16 = 0x0200;
const SINKHOLE_TTL: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BlockMode {
    #[default]
    Nxdomain,
    Sinkhole,
    Refused,
}

fn header(id: u16, query_flags: u16, rcode: u8, answers: u16, truncated: bool) -> [u8; HEADER_LEN] {
    let mut flags = FLAG_QR | FLAG_RA | (query_flags & FLAG_RD) | u16::from(rcode & 0xF);
    if truncated {
        flags |= FLAG_TC;
    }
    let id = id.to_be_bytes();
    let flags = flags.to_be_bytes();
    let answers = answers.to_be_bytes();
    [
        id[0], id[1], flags[0], flags[1], 0, 1, answers[0], answers[1], 0, 0, 0, 0,
    ]
}

fn question(packet: &[u8], query: &Query) -> Vec<u8> {
    packet
        .get(HEADER_LEN..query.question_end)
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

#[must_use]
pub fn error(packet: &[u8], query: &Query, rcode: u8) -> Vec<u8> {
    let mut out = header(query.id, query.flags, rcode, 0, false).to_vec();
    out.extend_from_slice(&question(packet, query));
    out
}

#[must_use]
pub fn truncated(packet: &[u8], query: &Query) -> Vec<u8> {
    let mut out = header(query.id, query.flags, NOERROR, 0, true).to_vec();
    out.extend_from_slice(&question(packet, query));
    out
}

#[must_use]
pub fn blocked(packet: &[u8], query: &Query, mode: BlockMode) -> Vec<u8> {
    match mode {
        BlockMode::Nxdomain => error(packet, query, NXDOMAIN),
        BlockMode::Refused => error(packet, query, REFUSED),
        BlockMode::Sinkhole => sinkhole(packet, query),
    }
}

fn sinkhole(packet: &[u8], query: &Query) -> Vec<u8> {
    let data: Vec<u8> = match query.qtype {
        TYPE_A => Ipv4Addr::UNSPECIFIED.octets().to_vec(),
        TYPE_AAAA => Ipv6Addr::UNSPECIFIED.octets().to_vec(),
        _ => return error(packet, query, NOERROR),
    };
    let mut out = header(query.id, query.flags, NOERROR, 1, false).to_vec();
    out.extend_from_slice(&question(packet, query));
    out.extend_from_slice(&[0xC0, 0x0C]);
    out.extend_from_slice(&query.qtype.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&SINKHOLE_TTL.to_be_bytes());
    out.extend_from_slice(&u16::try_from(data.len()).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(&data);
    out
}

#[must_use]
pub fn limit_for(query: &Query) -> usize {
    query
        .edns
        .map_or(512, |size| usize::from(size).clamp(512, 1232))
}

#[must_use]
pub fn fit(response: Vec<u8>, packet: &[u8], query: &Query, limit: usize) -> Vec<u8> {
    if response.len() <= limit {
        return response;
    }
    truncated(packet, query)
}

#[must_use]
pub fn rcode_of(response: &[u8]) -> Option<u8> {
    let flags = u16_at(response, 2)?;
    u8::try_from(flags & 0xF).ok()
}

pub fn set_id(response: &mut [u8], id: u16) {
    let bytes = id.to_be_bytes();
    if let Some(slot) = response.get_mut(0..2) {
        slot.copy_from_slice(&bytes);
    }
}
