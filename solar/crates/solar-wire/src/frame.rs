use solar_domain::{SolarError, SolarResult};

pub const MAGIC: [u8; 2] = *b"NX";
pub const MAX_PAYLOAD: usize = 64 * 1024;
const HEADER: usize = 2 + 1 + 1 + 8 + 4;
const CHECK: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Bulk = 0,
    Control = 1,
    Voice = 2,
    Alarm = 3,
}

impl Class {
    fn from_u8(value: u8) -> SolarResult<Self> {
        match value {
            0 => Ok(Self::Bulk),
            1 => Ok(Self::Control),
            2 => Ok(Self::Voice),
            3 => Ok(Self::Alarm),
            _ => Err(SolarError::invalid("solar.error.wire.class")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub class: Class,
    pub id: u64,
    pub payload: Vec<u8>,
}

fn checksum(bytes: &[u8]) -> [u8; CHECK] {
    let hash = blake3::hash(bytes);
    let mut out = [0u8; CHECK];
    out.copy_from_slice(hash.as_bytes().get(..CHECK).unwrap_or(&[0; CHECK]));
    out
}

impl Frame {
    pub fn encode(&self) -> SolarResult<Vec<u8>> {
        if self.payload.len() > MAX_PAYLOAD {
            return Err(SolarError::limit("solar.error.wire.payload"));
        }
        let length = u32::try_from(self.payload.len())
            .map_err(|_| SolarError::limit("solar.error.wire.payload"))?;
        let mut out = Vec::with_capacity(
            HEADER
                .saturating_add(self.payload.len())
                .saturating_add(CHECK),
        );
        out.extend_from_slice(&MAGIC);
        out.push(1);
        out.push(self.class as u8);
        out.extend_from_slice(&self.id.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(&self.payload);
        let check = checksum(&out);
        out.extend_from_slice(&check);
        Ok(out)
    }
}

#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
}

impl Decoder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, bytes: &[u8]) -> SolarResult<Vec<Frame>> {
        if self.buffer.len().saturating_add(bytes.len()) > MAX_PAYLOAD.saturating_mul(2) {
            self.buffer.clear();
            return Err(SolarError::limit("solar.error.wire.buffer"));
        }
        self.buffer.extend_from_slice(bytes);
        let mut frames = Vec::new();
        loop {
            match self.next_frame() {
                Ok(Some(frame)) => frames.push(frame),
                Ok(None) => return Ok(frames),
                Err(error) => {
                    self.buffer.clear();
                    return Err(error);
                }
            }
        }
    }

    fn next_frame(&mut self) -> SolarResult<Option<Frame>> {
        if self.buffer.len() < HEADER {
            return Ok(None);
        }
        if self.buffer.get(..2) != Some(&MAGIC[..]) || self.buffer.get(2) != Some(&1) {
            return Err(SolarError::invalid("solar.error.wire.magic"));
        }
        let class = Class::from_u8(self.buffer.get(3).copied().unwrap_or(255))?;
        let id = u64::from_be_bytes(read8(self.buffer.get(4..12)));
        let length = usize::try_from(u32::from_be_bytes(read4(self.buffer.get(12..16))))
            .map_err(|_| SolarError::limit("solar.error.wire.payload"))?;
        if length > MAX_PAYLOAD {
            return Err(SolarError::limit("solar.error.wire.payload"));
        }
        let total = HEADER.saturating_add(length).saturating_add(CHECK);
        if self.buffer.len() < total {
            return Ok(None);
        }
        let body = self
            .buffer
            .get(..total.saturating_sub(CHECK))
            .unwrap_or_default();
        let given = self
            .buffer
            .get(total.saturating_sub(CHECK)..total)
            .unwrap_or_default();
        if checksum(body) != given {
            return Err(SolarError::integrity("solar.error.wire.checksum"));
        }
        let payload = self
            .buffer
            .get(HEADER..HEADER.saturating_add(length))
            .unwrap_or_default()
            .to_vec();
        self.buffer.drain(..total);
        Ok(Some(Frame { class, id, payload }))
    }
}

fn read8(slice: Option<&[u8]>) -> [u8; 8] {
    let mut out = [0u8; 8];
    if let Some(s) = slice {
        out.copy_from_slice(s);
    }
    out
}

fn read4(slice: Option<&[u8]>) -> [u8; 4] {
    let mut out = [0u8; 4];
    if let Some(s) = slice {
        out.copy_from_slice(s);
    }
    out
}
