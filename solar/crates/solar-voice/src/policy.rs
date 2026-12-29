#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioPolicy {
    pub allow_cloud_transcription: bool,
    pub store_recordings: bool,
}

impl AudioPolicy {
    #[must_use]
    pub const fn may_leave_pc(self, user_consent_now: bool) -> bool {
        self.allow_cloud_transcription && user_consent_now
    }
}
