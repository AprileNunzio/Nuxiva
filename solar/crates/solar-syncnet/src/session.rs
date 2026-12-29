use std::io::{Read, Write};

use solar_domain::{SolarError, SolarResult};
use solar_sync::{DeviceRegistry, OpLog};
use solar_wire::Decoder;

use crate::message::Message;

const MAX_ROUNDS: usize = 64;

struct Link<'a, S: Read + Write> {
    stream: &'a mut S,
    decoder: Decoder,
    sent: u64,
    queued: Vec<Message>,
}

impl<S: Read + Write> Link<'_, S> {
    fn send(&mut self, message: &Message) -> SolarResult<()> {
        self.sent = self.sent.saturating_add(1);
        let bytes = message.to_frame(self.sent)?;
        self.stream
            .write_all(&bytes)
            .map_err(|e| SolarError::io("solar.error.syncnet.write", &e))
    }

    fn receive(&mut self) -> SolarResult<Message> {
        let mut chunk = [0u8; 4096];
        for _ in 0..MAX_ROUNDS.saturating_mul(1024) {
            if !self.queued.is_empty() {
                return Ok(self.queued.remove(0));
            }
            let n = self
                .stream
                .read(&mut chunk)
                .map_err(|e| SolarError::io("solar.error.syncnet.read", &e))?;
            if n == 0 {
                return Err(SolarError::invalid("solar.error.syncnet.closed"));
            }
            for frame in self.decoder.feed(chunk.get(..n).unwrap_or_default())? {
                self.queued.push(Message::from_frame(&frame)?);
            }
        }
        Err(SolarError::limit("solar.error.syncnet.stalled"))
    }
}

fn link<S: Read + Write>(stream: &mut S) -> Link<'_, S> {
    Link {
        stream,
        decoder: Decoder::new(),
        sent: 0,
        queued: Vec::new(),
    }
}

fn apply_batches<S: Read + Write>(
    link: &mut Link<'_, S>,
    log: &mut OpLog,
    registry: &DeviceRegistry,
) -> SolarResult<usize> {
    let mut applied = 0usize;
    for _ in 0..MAX_ROUNDS {
        match link.receive()? {
            Message::Ops { ops } => {
                for wire in ops {
                    if log.apply(wire.into_op()?, registry)? {
                        applied = applied.saturating_add(1);
                    }
                }
            }
            Message::Done => return Ok(applied),
            Message::Vector { .. } => {
                return Err(SolarError::invalid("solar.error.syncnet.unexpected"));
            }
        }
    }
    Err(SolarError::limit("solar.error.syncnet.stalled"))
}

fn push_missing<S: Read + Write>(
    link: &mut Link<'_, S>,
    log: &OpLog,
    remote: &solar_sync::VersionVector,
) -> SolarResult<()> {
    for batch in Message::ops(&log.missing_for(remote)) {
        link.send(&batch)?;
    }
    link.send(&Message::Done)
}

pub fn exchange_as_client<S: Read + Write>(
    stream: &mut S,
    log: &mut OpLog,
    registry: &DeviceRegistry,
) -> SolarResult<usize> {
    let mut link = link(stream);
    link.send(&Message::vector(&log.vector()))?;
    let remote = link.receive()?.into_vector()?;
    let applied = apply_batches(&mut link, log, registry)?;
    push_missing(&mut link, log, &remote)?;
    Ok(applied)
}

pub fn exchange_as_server<S: Read + Write>(
    stream: &mut S,
    log: &mut OpLog,
    registry: &DeviceRegistry,
) -> SolarResult<usize> {
    let mut link = link(stream);
    let remote = link.receive()?.into_vector()?;
    link.send(&Message::vector(&log.vector()))?;
    push_missing(&mut link, log, &remote)?;
    apply_batches(&mut link, log, registry)
}
