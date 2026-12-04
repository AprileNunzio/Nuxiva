use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MechError {
    TooLarge,
    BadJson,
    BadKind,
    BadField(&'static str),
    UnknownMaterial,
    UnknownFastener,
}

impl MechError {
    #[must_use]
    pub fn code(self) -> String {
        match self {
            Self::TooLarge => "mech_too_large".to_owned(),
            Self::BadJson => "mech_bad_json".to_owned(),
            Self::BadKind => "mech_bad_kind".to_owned(),
            Self::BadField(name) => format!("mech_bad_{name}"),
            Self::UnknownMaterial => "mech_unknown_material".to_owned(),
            Self::UnknownFastener => "mech_unknown_fastener".to_owned(),
        }
    }
}

impl fmt::Display for MechError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.code())
    }
}

impl std::error::Error for MechError {}

pub type MechResult<T> = Result<T, MechError>;
