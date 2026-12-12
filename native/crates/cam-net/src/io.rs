use std::io::Read;
use std::net::TcpStream;
use std::time::Duration;

use nuxiva_cam_proto::{CamError, CamResult};

use crate::guard::Target;

pub const LIMIT: usize = 1_048_576;

pub fn connect(target: Target, timeout: Duration) -> CamResult<TcpStream> {
    let stream =
        TcpStream::connect_timeout(&target.addr(), timeout).map_err(|error| {
            match error.kind() {
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => CamError::Timeout,
                _ => CamError::NetUnreachable,
            }
        })?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|_| CamError::NetUnreachable)?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|_| CamError::NetUnreachable)?;
    stream
        .set_nodelay(true)
        .map_err(|_| CamError::NetUnreachable)?;
    Ok(stream)
}

pub fn read_limited<R: Read>(reader: &mut R, limit: usize) -> CamResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        let read = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(_) => return Err(CamError::NetUnreachable),
        };
        let part = chunk.get(..read).ok_or(CamError::BadResponse)?;
        if out.len().saturating_add(part.len()) > limit {
            return Err(CamError::TooLarge);
        }
        out.extend_from_slice(part);
    }
    Ok(out)
}
