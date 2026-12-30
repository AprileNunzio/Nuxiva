use solar_domain::{SolarError, SolarResult};

pub const MAX_MESSAGE: usize = 1280;
const MAX_OPTIONS: usize = 32;
const MAX_TOKEN: usize = 8;
const PAYLOAD_MARKER: u8 = 0xff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Confirmable,
    NonConfirmable,
    Ack,
    Reset,
}

impl Kind {
    const fn bits(self) -> u8 {
        match self {
            Self::Confirmable => 0,
            Self::NonConfirmable => 1,
            Self::Ack => 2,
            Self::Reset => 3,
        }
    }

    const fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::Confirmable,
            1 => Self::NonConfirmable,
            2 => Self::Ack,
            _ => Self::Reset,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub kind: Kind,
    pub code: u8,
    pub message_id: u16,
    pub token: Vec<u8>,
    pub options: Vec<(u16, Vec<u8>)>,
    pub payload: Vec<u8>,
}

fn malformed() -> SolarError {
    SolarError::invalid("solar.error.integrations.coap")
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn byte(&mut self) -> SolarResult<u8> {
        let value = *self.data.get(self.pos).ok_or_else(malformed)?;
        self.pos = self.pos.saturating_add(1);
        Ok(value)
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn take(&mut self, len: usize) -> SolarResult<&'a [u8]> {
        let end = self.pos.checked_add(len).ok_or_else(malformed)?;
        let slice = self.data.get(self.pos..end).ok_or_else(malformed)?;
        self.pos = end;
        Ok(slice)
    }

    fn rest(&mut self) -> &'a [u8] {
        let slice = self.data.get(self.pos..).unwrap_or(&[]);
        self.pos = self.data.len();
        slice
    }

    fn extended(&mut self, nibble: u8) -> SolarResult<u16> {
        match nibble {
            0..=12 => Ok(u16::from(nibble)),
            13 => Ok(u16::from(self.byte()?).saturating_add(13)),
            14 => {
                let high = u16::from(self.byte()?);
                let low = u16::from(self.byte()?);
                Ok((high << 8 | low).saturating_add(269))
            }
            _ => Err(malformed()),
        }
    }
}

fn push_extended(
    nibble_out: &mut u8,
    ext: &mut Vec<u8>,
    value: usize,
    shift: u8,
) -> SolarResult<()> {
    let nibble = if value < 13 {
        u8::try_from(value).map_err(|_| malformed())?
    } else if value < 269 {
        ext.push(u8::try_from(value.saturating_sub(13)).map_err(|_| malformed())?);
        13
    } else {
        let adjusted = u16::try_from(value.saturating_sub(269)).map_err(|_| malformed())?;
        ext.extend_from_slice(&adjusted.to_be_bytes());
        14
    };
    *nibble_out |= nibble << shift;
    Ok(())
}

impl Message {
    pub fn encode(&self) -> SolarResult<Vec<u8>> {
        if self.token.len() > MAX_TOKEN || self.options.len() > MAX_OPTIONS {
            return Err(malformed());
        }
        let tkl = u8::try_from(self.token.len()).map_err(|_| malformed())?;
        let mut out = vec![0x40 | (self.kind.bits() << 4) | tkl, self.code];
        out.extend_from_slice(&self.message_id.to_be_bytes());
        out.extend_from_slice(&self.token);
        let mut sorted = self.options.clone();
        sorted.sort_by_key(|(number, _)| *number);
        let mut previous = 0u16;
        for (number, value) in &sorted {
            let delta = usize::from(number.saturating_sub(previous));
            let mut head = 0u8;
            let mut ext = Vec::new();
            push_extended(&mut head, &mut ext, delta, 4)?;
            push_extended(&mut head, &mut ext, value.len(), 0)?;
            out.push(head);
            out.extend_from_slice(&ext);
            out.extend_from_slice(value);
            previous = *number;
        }
        if !self.payload.is_empty() {
            out.push(PAYLOAD_MARKER);
            out.extend_from_slice(&self.payload);
        }
        if out.len() > MAX_MESSAGE {
            return Err(SolarError::limit("solar.error.integrations.coap_size"));
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_MESSAGE {
            return Err(SolarError::limit("solar.error.integrations.coap_size"));
        }
        let mut reader = Reader::new(bytes);
        let head = reader.byte()?;
        if head >> 6 != 1 {
            return Err(malformed());
        }
        let token_len = usize::from(head & 0x0f);
        if token_len > MAX_TOKEN {
            return Err(malformed());
        }
        let code = reader.byte()?;
        let message_id = u16::from(reader.byte()?) << 8 | u16::from(reader.byte()?);
        let token = reader.take(token_len)?.to_vec();
        let mut options = Vec::new();
        let mut number = 0u16;
        let mut payload = Vec::new();
        while let Some(next) = reader.peek() {
            if next == PAYLOAD_MARKER {
                reader.byte()?;
                let rest = reader.rest();
                if rest.is_empty() {
                    return Err(malformed());
                }
                payload = rest.to_vec();
                break;
            }
            let head = reader.byte()?;
            let delta = reader.extended(head >> 4)?;
            let len = usize::from(reader.extended(head & 0x0f)?);
            number = number.checked_add(delta).ok_or_else(malformed)?;
            if options.len() >= MAX_OPTIONS {
                return Err(SolarError::limit("solar.error.integrations.coap_options"));
            }
            options.push((number, reader.take(len)?.to_vec()));
        }
        Ok(Self {
            kind: Kind::from_bits(head >> 4),
            code,
            message_id,
            token,
            options,
            payload,
        })
    }

    #[must_use]
    pub fn option(&self, number: u16) -> Option<&[u8]> {
        self.options
            .iter()
            .find(|(n, _)| *n == number)
            .map(|(_, v)| v.as_slice())
    }
}
