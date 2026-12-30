use crate::path::VfsPath;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Root,
    Users,
    Shared,
    Apps,
    AppData,
    System,
    Mounts,
    Trash,
    Unknown,
}

impl Zone {
    #[must_use]
    pub fn of(path: &VfsPath) -> Self {
        match path.segment(0) {
            None => Self::Root,
            Some("utenti") => Self::Users,
            Some("condivisi") => Self::Shared,
            Some("applicazioni") => Self::Apps,
            Some("dati") => Self::AppData,
            Some("sistema") => Self::System,
            Some("montaggi") => Self::Mounts,
            Some("cestino") => Self::Trash,
            Some(_) => Self::Unknown,
        }
    }
}
