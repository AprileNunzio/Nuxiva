use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

use solar_domain::{ConversationId, ProjectId, SolarError, SolarResult};

pub const MAX_FRAME_BYTES: u32 = 2 << 20;
pub const ZERO_HASH: [u8; 32] = [0u8; 32];
const CONTEXT: &[u8] = b"solar.chat.v1";

pub fn aad(project: ProjectId, conversation: ConversationId, seq: u64, prev: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(CONTEXT.len().saturating_add(16 + 16 + 8 + 32));
    out.extend_from_slice(CONTEXT);
    out.extend_from_slice(project.as_bytes());
    out.extend_from_slice(conversation.as_bytes());
    out.extend_from_slice(&seq.to_be_bytes());
    out.extend_from_slice(prev);
    out
}

pub fn read_frames(path: &Path) -> SolarResult<Vec<Vec<u8>>> {
    let file = File::open(path).map_err(|e| SolarError::io("solar.error.chat.read", &e))?;
    let mut reader = BufReader::new(file);
    let mut frames = Vec::new();
    loop {
        let pending = reader
            .fill_buf()
            .map_err(|e| SolarError::io("solar.error.chat.read", &e))?
            .is_empty();
        if pending {
            break;
        }
        let mut head = [0u8; 4];
        reader
            .read_exact(&mut head)
            .map_err(|_| SolarError::integrity("solar.error.chat.truncated"))?;
        let len = u32::from_be_bytes(head);
        if len == 0 || len > MAX_FRAME_BYTES {
            return Err(SolarError::integrity("solar.error.chat.frame_size"));
        }
        let mut body = vec![
            0u8;
            usize::try_from(len)
                .map_err(|_| SolarError::integrity("solar.error.chat.frame_size"))?
        ];
        reader
            .read_exact(&mut body)
            .map_err(|_| SolarError::integrity("solar.error.chat.truncated"))?;
        frames.push(body);
    }
    Ok(frames)
}

pub fn append_frame(path: &Path, blob: &[u8], create: bool) -> SolarResult<()> {
    let len =
        u32::try_from(blob.len()).map_err(|_| SolarError::limit("solar.error.chat.frame_size"))?;
    if len > MAX_FRAME_BYTES {
        return Err(SolarError::limit("solar.error.chat.frame_size"));
    }
    let mut options = OpenOptions::new();
    if create {
        options.write(true).create_new(true);
    } else {
        options.append(true);
    }
    let mut file = options
        .open(path)
        .map_err(|e| SolarError::io("solar.error.chat.append", &e))?;
    let mut record = Vec::with_capacity(blob.len().saturating_add(4));
    record.extend_from_slice(&len.to_be_bytes());
    record.extend_from_slice(blob);
    file.write_all(&record)
        .and_then(|()| file.sync_all())
        .map_err(|e| SolarError::io("solar.error.chat.append", &e))
}

pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}
