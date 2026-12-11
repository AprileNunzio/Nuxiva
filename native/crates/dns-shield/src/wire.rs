pub const HEADER_LEN: usize = 12;
pub const MAX_NAME: usize = 253;
const MAX_LABEL: usize = 63;
const MAX_HOPS: usize = 16;

pub const TYPE_A: u16 = 1;
pub const TYPE_CNAME: u16 = 5;
pub const TYPE_AAAA: u16 = 28;
pub const TYPE_OPT: u16 = 41;
pub const TYPE_ANY: u16 = 255;

#[must_use]
pub fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let end = at.checked_add(2)?;
    let slice = bytes.get(at..end)?;
    Some(u16::from_be_bytes([*slice.first()?, *slice.get(1)?]))
}

#[must_use]
pub fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let slice = bytes.get(at..end)?;
    Some(u32::from_be_bytes([
        *slice.first()?,
        *slice.get(1)?,
        *slice.get(2)?,
        *slice.get(3)?,
    ]))
}

#[must_use]
pub fn read_name(bytes: &[u8], start: usize) -> Option<(String, usize)> {
    let mut name = String::new();
    let mut at = start;
    let mut resume: Option<usize> = None;
    let mut hops = 0usize;
    loop {
        let len = usize::from(*bytes.get(at)?);
        if len & 0xC0 == 0xC0 {
            let low = usize::from(*bytes.get(at.checked_add(1)?)?);
            let target = ((len & 0x3F) << 8) | low;
            if resume.is_none() {
                resume = Some(at.checked_add(2)?);
            }
            hops = hops.checked_add(1)?;
            if hops > MAX_HOPS || target >= bytes.len() {
                return None;
            }
            at = target;
            continue;
        }
        if len & 0xC0 != 0 {
            return None;
        }
        let label_start = at.checked_add(1)?;
        if len == 0 {
            let after = resume.unwrap_or(label_start);
            return Some((name, after));
        }
        if len > MAX_LABEL {
            return None;
        }
        let label_end = label_start.checked_add(len)?;
        let label = bytes.get(label_start..label_end)?;
        if !name.is_empty() {
            name.push('.');
        }
        for byte in label {
            let lower = byte.to_ascii_lowercase();
            if !(lower.is_ascii_alphanumeric() || matches!(lower, b'-' | b'_' | b'*')) {
                return None;
            }
            name.push(char::from(lower));
        }
        if name.len() > MAX_NAME {
            return None;
        }
        at = label_end;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub id: u16,
    pub flags: u16,
    pub name: String,
    pub qtype: u16,
    pub qclass: u16,
    pub question_end: usize,
    pub edns: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Malformed {
    Short,
    NotQuery,
    Opcode,
    Count,
    Name,
}

pub fn parse_query(packet: &[u8]) -> Result<Query, Malformed> {
    let flags = u16_at(packet, 2).ok_or(Malformed::Short)?;
    let id = u16_at(packet, 0).ok_or(Malformed::Short)?;
    if flags & 0x8000 != 0 {
        return Err(Malformed::NotQuery);
    }
    if (flags >> 11) & 0xF != 0 {
        return Err(Malformed::Opcode);
    }
    let qd = u16_at(packet, 4).ok_or(Malformed::Short)?;
    let an = u16_at(packet, 6).ok_or(Malformed::Short)?;
    let ns = u16_at(packet, 8).ok_or(Malformed::Short)?;
    let ar = u16_at(packet, 10).ok_or(Malformed::Short)?;
    if qd != 1 || an != 0 || ns != 0 || ar > 4 {
        return Err(Malformed::Count);
    }
    let (name, after) = read_name(packet, HEADER_LEN).ok_or(Malformed::Name)?;
    let qtype = u16_at(packet, after).ok_or(Malformed::Short)?;
    let qclass_at = after.checked_add(2).ok_or(Malformed::Short)?;
    let qclass = u16_at(packet, qclass_at).ok_or(Malformed::Short)?;
    let question_end = qclass_at.checked_add(2).ok_or(Malformed::Short)?;
    let edns = opt_size(packet, question_end, ar);
    Ok(Query {
        id,
        flags,
        name,
        qtype,
        qclass,
        question_end,
        edns,
    })
}

fn opt_size(packet: &[u8], start: usize, count: u16) -> Option<u16> {
    let mut at = start;
    for _ in 0..count {
        let (_, after) = read_name(packet, at)?;
        let rtype = u16_at(packet, after)?;
        let class_at = after.checked_add(2)?;
        let class = u16_at(packet, class_at)?;
        let len_at = class_at.checked_add(6)?;
        let rdlen = usize::from(u16_at(packet, len_at)?);
        if rtype == TYPE_OPT {
            return Some(class);
        }
        at = len_at.checked_add(2)?.checked_add(rdlen)?;
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub rtype: u16,
    pub ttl_at: usize,
    pub ttl: u32,
    pub data_at: usize,
    pub data_len: usize,
}

#[must_use]
pub fn records(packet: &[u8], question_end: usize) -> Option<Vec<Record>> {
    let total = [6usize, 8, 10].iter().try_fold(0usize, |sum, at| {
        sum.checked_add(usize::from(u16_at(packet, *at)?))
    })?;
    if total > 256 {
        return None;
    }
    let mut out = Vec::new();
    let mut at = question_end;
    for _ in 0..total {
        let (_, after) = read_name(packet, at)?;
        let rtype = u16_at(packet, after)?;
        let ttl_at = after.checked_add(4)?;
        let ttl = u32_at(packet, ttl_at)?;
        let len_at = ttl_at.checked_add(4)?;
        let data_len = usize::from(u16_at(packet, len_at)?);
        let data_at = len_at.checked_add(2)?;
        let end = data_at.checked_add(data_len)?;
        if end > packet.len() {
            return None;
        }
        out.push(Record {
            rtype,
            ttl_at,
            ttl,
            data_at,
            data_len,
        });
        at = end;
    }
    Some(out)
}
