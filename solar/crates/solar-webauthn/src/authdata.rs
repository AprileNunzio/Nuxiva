use ciborium::value::Value;
use p256::ecdsa::VerifyingKey;
use sha2::{Digest, Sha256};
use solar_domain::{SolarError, SolarResult};

const FLAG_UP: u8 = 0x01;
const FLAG_UV: u8 = 0x04;
const FLAG_AT: u8 = 0x40;

pub struct AuthData<'a> {
    pub flags: u8,
    pub counter: u32,
    pub rest: &'a [u8],
}

pub fn parse<'a>(data: &'a [u8], rp_id: &str) -> SolarResult<AuthData<'a>> {
    let bad = || SolarError::invalid("solar.error.webauthn.auth_data");
    let hash = data.get(..32).ok_or_else(bad)?;
    let flags = *data.get(32).ok_or_else(bad)?;
    let counter_bytes: [u8; 4] = data
        .get(33..37)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(bad)?;
    if hash != Sha256::digest(rp_id.as_bytes()).as_slice() {
        return Err(SolarError::denied("solar.error.webauthn.rp_id"));
    }
    if flags & FLAG_UP == 0 || flags & FLAG_UV == 0 {
        return Err(SolarError::denied("solar.error.webauthn.user_verification"));
    }
    Ok(AuthData {
        flags,
        counter: u32::from_be_bytes(counter_bytes),
        rest: data.get(37..).ok_or_else(bad)?,
    })
}

pub struct Attested {
    pub id: Vec<u8>,
    pub public_key: Vec<u8>,
}

fn integer(map: &[(Value, Value)], key: i128) -> Option<&Value> {
    map.iter()
        .find(|(k, _)| k.as_integer().is_some_and(|i| i128::from(i) == key))
        .map(|(_, v)| v)
}

fn coordinate(map: &[(Value, Value)], key: i128) -> SolarResult<&[u8]> {
    match integer(map, key) {
        Some(Value::Bytes(bytes)) if bytes.len() == 32 => Ok(bytes),
        _ => Err(SolarError::invalid("solar.error.webauthn.cose_key")),
    }
}

pub fn attested(auth: &AuthData<'_>) -> SolarResult<Attested> {
    let bad = || SolarError::invalid("solar.error.webauthn.auth_data");
    if auth.flags & FLAG_AT == 0 {
        return Err(bad());
    }
    let len_bytes: [u8; 2] = auth
        .rest
        .get(16..18)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(bad)?;
    let id_len = usize::from(u16::from_be_bytes(len_bytes));
    let id_end = 18usize.saturating_add(id_len);
    let id = auth.rest.get(18..id_end).ok_or_else(bad)?.to_vec();
    if id.is_empty() || id.len() > 1024 {
        return Err(bad());
    }
    let mut cose = auth.rest.get(id_end..).ok_or_else(bad)?;
    let value: Value = ciborium::de::from_reader(&mut cose)
        .map_err(|_| SolarError::invalid("solar.error.webauthn.cose_key"))?;
    let Value::Map(map) = value else {
        return Err(SolarError::invalid("solar.error.webauthn.cose_key"));
    };
    let is = |key: i128, expected: i128| {
        integer(&map, key)
            .and_then(Value::as_integer)
            .is_some_and(|i| i128::from(i) == expected)
    };
    if !(is(1, 2) && is(3, -7) && is(-1, 1)) {
        return Err(SolarError::invalid("solar.error.webauthn.algorithm"));
    }
    let mut point = vec![0x04];
    point.extend_from_slice(coordinate(&map, -2)?);
    point.extend_from_slice(coordinate(&map, -3)?);
    VerifyingKey::from_sec1_bytes(&point)
        .map_err(|_| SolarError::crypto("solar.error.webauthn.public_key"))?;
    Ok(Attested {
        id,
        public_key: point,
    })
}
