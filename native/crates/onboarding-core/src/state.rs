use std::collections::BTreeSet;

pub const EPHEMERAL_TTL_SECS: f64 = 90.0;
pub const MAX_CHAT_QUESTIONS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    DisambiguateTarget,
    PendingConsent,
    Active,
    Completed,
    Aborted,
}

impl Phase {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::DisambiguateTarget => "disambiguate_target",
            Self::PendingConsent => "pending_consent",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Aborted => "aborted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BiometricProgress {
    pub face_pct: u8,
    pub traits_pct: u8,
    pub voice_pct: u8,
    pub facts_count: u16,
}

impl BiometricProgress {
    #[must_use]
    pub const fn zero() -> Self {
        Self {
            face_pct: 0,
            traits_pct: 0,
            voice_pct: 0,
            facts_count: 0,
        }
    }

    #[must_use]
    pub const fn overall_pct(self) -> u8 {
        let f = self.face_pct as u16;
        let t = self.traits_pct as u16;
        let v = self.voice_pct as u16;
        let sum = f.saturating_add(t).saturating_add(v);
        #[allow(clippy::cast_possible_truncation)]
        let pct = (sum / 3) as u8;
        pct
    }
}

#[derive(Debug, Clone)]
pub struct OnboardingSession {
    pub session_id: String,
    pub presenter_slug: String,
    pub target_name: String,
    pub target_slug: String,
    pub relation_hint: String,
    pub locked_track_id: Option<u64>,
    pub phase: Phase,
    pub consent_granted: bool,
    pub chat_opt_out: bool,
    pub started_at: f64,
    pub updated_at: f64,
    pub questions_asked: u32,
    pub progress: BiometricProgress,
    pub filled_slots: BTreeSet<String>,
    pub asked_slots: BTreeSet<String>,
    pub observed_traits: BTreeSet<String>,
}

impl OnboardingSession {
    #[must_use]
    pub fn start(
        session_id: String,
        presenter_slug: String,
        target_name: String,
        target_slug: String,
        relation_hint: String,
        unknown_tracks: &[u64],
        now: f64,
    ) -> Self {
        let (phase, locked_track_id) = match unknown_tracks.len().cmp(&1) {
            std::cmp::Ordering::Equal => (Phase::PendingConsent, unknown_tracks.first().copied()),
            std::cmp::Ordering::Greater => (Phase::DisambiguateTarget, None),
            std::cmp::Ordering::Less => (Phase::PendingConsent, None),
        };
        Self {
            session_id,
            presenter_slug,
            target_name,
            target_slug,
            relation_hint,
            locked_track_id,
            phase,
            consent_granted: false,
            chat_opt_out: false,
            started_at: now,
            updated_at: now,
            questions_asked: 0,
            progress: BiometricProgress::zero(),
            filled_slots: BTreeSet::new(),
            asked_slots: BTreeSet::new(),
            observed_traits: BTreeSet::new(),
        }
    }

    pub fn lock_track(&mut self, track_id: u64, now: f64) -> bool {
        if self.phase != Phase::DisambiguateTarget && self.phase != Phase::PendingConsent {
            return false;
        }
        self.locked_track_id = Some(track_id);
        self.phase = Phase::PendingConsent;
        self.updated_at = now;
        true
    }

    pub fn set_consent(&mut self, granted: bool, now: f64) -> Phase {
        self.updated_at = now;
        if self.phase != Phase::PendingConsent && self.phase != Phase::DisambiguateTarget {
            return self.phase;
        }
        if granted {
            self.consent_granted = true;
            self.phase = Phase::Active;
        } else {
            self.consent_granted = false;
            self.phase = Phase::Aborted;
        }
        self.phase
    }

    pub fn check_ttl(&mut self, now: f64) -> Phase {
        let elapsed = now - self.updated_at;
        if (self.phase == Phase::PendingConsent || self.phase == Phase::DisambiguateTarget)
            && elapsed >= EPHEMERAL_TTL_SECS
        {
            self.phase = Phase::Aborted;
        }
        self.phase
    }

    pub fn set_chat_opt_out(&mut self, opt_out: bool, now: f64) {
        self.chat_opt_out = opt_out;
        self.updated_at = now;
    }

    pub fn record_progress(&mut self, face_pct: u8, traits_pct: u8, voice_pct: u8, now: f64) {
        if self.phase != Phase::Active {
            return;
        }
        self.progress.face_pct = face_pct.min(100);
        self.progress.traits_pct = traits_pct.min(100);
        self.progress.voice_pct = voice_pct.min(100);
        self.updated_at = now;
    }

    pub fn mark_slot_filled(&mut self, slot: &str, now: f64) {
        if self.phase != Phase::Active {
            return;
        }
        let clean = slot.trim().to_ascii_lowercase();
        if !clean.is_empty() && self.filled_slots.insert(clean) {
            self.progress.facts_count = self.progress.facts_count.saturating_add(1);
        }
        self.updated_at = now;
    }

    pub fn mark_trait_observed(&mut self, trait_name: &str, now: f64) {
        let clean = trait_name.trim().to_ascii_lowercase();
        if !clean.is_empty() {
            self.observed_traits.insert(clean);
            self.updated_at = now;
        }
    }

    pub fn mark_slot_asked(&mut self, slot: &str, now: f64) {
        let clean = slot.trim().to_ascii_lowercase();
        if !clean.is_empty() && self.asked_slots.insert(clean) {
            self.questions_asked = self.questions_asked.saturating_add(1);
        }
        self.updated_at = now;
    }

    pub fn complete(&mut self, now: f64) {
        if self.phase == Phase::Active {
            self.phase = Phase::Completed;
            self.updated_at = now;
        }
    }

    pub fn abort(&mut self, now: f64) {
        self.consent_granted = false;
        self.phase = Phase::Aborted;
        self.updated_at = now;
    }

    #[must_use]
    pub fn can_persist(&self) -> bool {
        self.consent_granted && (self.phase == Phase::Active || self.phase == Phase::Completed)
    }

    #[must_use]
    pub fn should_ask_more(&self) -> bool {
        self.phase == Phase::Active
            && !self.chat_opt_out
            && self.questions_asked < MAX_CHAT_QUESTIONS
    }
}
