use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeetingError {
    TooLarge,
    BadJson,
    BadOp,
    BadField(&'static str),
    NotOpen,
    NotParticipant,
    NotChair,
    NoSuchMessage,
    NotAllowed(&'static str),
    OpenObligations,
    Full,
}

impl MeetingError {
    #[must_use]
    pub fn code(self) -> String {
        match self {
            Self::TooLarge => "meeting_too_large".to_owned(),
            Self::BadJson => "meeting_bad_json".to_owned(),
            Self::BadOp => "meeting_bad_op".to_owned(),
            Self::BadField(name) => format!("meeting_bad_{name}"),
            Self::NotOpen => "meeting_not_open".to_owned(),
            Self::NotParticipant => "meeting_not_participant".to_owned(),
            Self::NotChair => "meeting_not_chair".to_owned(),
            Self::NoSuchMessage => "meeting_no_such_message".to_owned(),
            Self::NotAllowed(why) => format!("meeting_not_allowed_{why}"),
            Self::OpenObligations => "meeting_open_obligations".to_owned(),
            Self::Full => "meeting_full".to_owned(),
        }
    }
}

impl fmt::Display for MeetingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.code())
    }
}

impl std::error::Error for MeetingError {}

pub type MeetingResult<T> = Result<T, MeetingError>;
