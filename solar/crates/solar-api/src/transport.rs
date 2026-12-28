use std::io::{Read, Write};

use solar_domain::{SolarError, SolarResult};

use crate::app::Api;
use crate::rpc::MAX_FRAME;

pub fn read_frame<R: Read>(reader: &mut R) -> SolarResult<Option<Vec<u8>>> {
    let mut head = [0u8; 4];
    let mut got = 0usize;
    while got < head.len() {
        let slot = head
            .get_mut(got..)
            .ok_or(SolarError::integrity("solar.error.api.frame"))?;
        match reader.read(slot) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(SolarError::integrity("solar.error.api.frame")),
            Ok(n) => got = got.saturating_add(n),
            Err(e) => return Err(SolarError::io("solar.error.api.read", &e)),
        }
    }
    let len = usize::try_from(u32::from_be_bytes(head))
        .map_err(|_| SolarError::limit("solar.error.api.too_large"))?;
    if len > MAX_FRAME {
        return Err(SolarError::limit("solar.error.api.too_large"));
    }
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|_| SolarError::integrity("solar.error.api.frame"))?;
    Ok(Some(body))
}

pub fn write_frame<W: Write>(writer: &mut W, bytes: &[u8]) -> SolarResult<()> {
    let len =
        u32::try_from(bytes.len()).map_err(|_| SolarError::limit("solar.error.api.too_large"))?;
    writer
        .write_all(&len.to_be_bytes())
        .and_then(|()| writer.write_all(bytes))
        .and_then(|()| writer.flush())
        .map_err(|e| SolarError::io("solar.error.api.write", &e))
}

pub fn serve_stream<S: Read + Write>(api: &Api, stream: &mut S) -> SolarResult<()> {
    let Some(hello) = read_frame(stream)? else {
        return Ok(());
    };
    let token = String::from_utf8(hello)
        .map_err(|_| SolarError::denied("solar.error.api.unauthenticated"))?;
    let ok = api.handle_with_token(
        &token,
        br#"{"jsonrpc":"2.0","id":0,"method":"system.info"}"#,
    );
    let accepted = ok
        .as_deref()
        .is_some_and(|b| !b.windows(5).any(|w| w == b"error"));
    write_frame(stream, if accepted { b"ok" } else { b"no" })?;
    if !accepted {
        return Err(SolarError::denied("solar.error.api.unauthenticated"));
    }
    while let Some(frame) = read_frame(stream)? {
        if let Some(reply) = api.handle_with_token(&token, &frame) {
            write_frame(stream, &reply)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
pub fn serve_unix(
    api: &std::sync::Arc<Api>,
    listener: &std::os::unix::net::UnixListener,
) -> SolarResult<()> {
    for incoming in listener.incoming() {
        let mut stream = incoming.map_err(|e| SolarError::io("solar.error.api.accept", &e))?;
        let api = std::sync::Arc::clone(api);
        std::thread::spawn(move || serve_stream(&api, &mut stream));
    }
    Ok(())
}
