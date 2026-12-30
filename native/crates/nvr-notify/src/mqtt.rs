const MAX_PACKET: usize = 262_144;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MqttError {
    Field,
    Size,
    Refused,
    Io,
}

fn put_str(out: &mut Vec<u8>, value: &str) -> Result<(), MqttError> {
    let len = u16::try_from(value.len()).map_err(|_| MqttError::Field)?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

fn frame(first: u8, body: &[u8]) -> Result<Vec<u8>, MqttError> {
    if body.len() > MAX_PACKET {
        return Err(MqttError::Size);
    }
    let mut out = vec![first];
    let mut rest = body.len();
    loop {
        let mut digit = u8::try_from(rest % 128).map_err(|_| MqttError::Size)?;
        rest /= 128;
        if rest > 0 {
            digit |= 0x80;
        }
        out.push(digit);
        if rest == 0 {
            break;
        }
    }
    out.extend_from_slice(body);
    Ok(out)
}

fn clean(value: &str) -> bool {
    !value.is_empty() && !value.chars().any(|c| c.is_control() || c == '\0')
}

pub fn connect(
    client_id: &str,
    user: Option<&str>,
    pass: Option<&str>,
    keep_alive: u16,
) -> Result<Vec<u8>, MqttError> {
    if !clean(client_id) {
        return Err(MqttError::Field);
    }
    let mut flags = 0x02u8;
    if user.is_some() {
        flags |= 0x80;
        if pass.is_some() {
            flags |= 0x40;
        }
    }
    let mut body = Vec::new();
    put_str(&mut body, "MQTT")?;
    body.push(4);
    body.push(flags);
    body.extend_from_slice(&keep_alive.to_be_bytes());
    put_str(&mut body, client_id)?;
    if let Some(u) = user {
        put_str(&mut body, u)?;
        if let Some(p) = pass {
            put_str(&mut body, p)?;
        }
    }
    frame(0x10, &body)
}

pub fn publish(topic: &str, payload: &[u8], retain: bool) -> Result<Vec<u8>, MqttError> {
    if !clean(topic) || topic.contains(['#', '+']) {
        return Err(MqttError::Field);
    }
    let mut body = Vec::new();
    put_str(&mut body, topic)?;
    body.extend_from_slice(payload);
    frame(0x30 | u8::from(retain), &body)
}

#[must_use]
pub fn disconnect() -> Vec<u8> {
    vec![0xe0, 0x00]
}

pub fn check_connack(reply: &[u8]) -> Result<(), MqttError> {
    match reply {
        [0x20, 0x02, _, 0x00] => Ok(()),
        _ => Err(MqttError::Refused),
    }
}
