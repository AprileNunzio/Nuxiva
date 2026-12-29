#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileState {
    pub hash: [u8; 32],
    pub base: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Unchanged,
    TakeLocal,
    TakeRemote,
    ConflictCopy,
}

#[must_use]
pub fn resolve_file(local: &FileState, remote: &FileState) -> Resolution {
    if local.hash == remote.hash {
        return Resolution::Unchanged;
    }
    let local_changed = local.hash != local.base;
    let remote_changed = remote.hash != remote.base;
    match (local_changed, remote_changed) {
        (true, true) => Resolution::ConflictCopy,
        (true, false) => Resolution::TakeLocal,
        _ => Resolution::TakeRemote,
    }
}
