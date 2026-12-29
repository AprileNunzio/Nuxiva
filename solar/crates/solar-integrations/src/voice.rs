#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Listening,
    Thinking,
    Speaking,
    FollowUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    WakeWord,
    SpeechStarted,
    SpeechEnded,
    ResponseReady,
    ResponseDone,
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    StartCapture,
    CancelSynthesis,
    StartSynthesis,
    CloseWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickCommand {
    Yes,
    No,
    Wait,
    Continue,
}

#[derive(Debug)]
pub struct Session {
    phase: Phase,
    window_ms: u64,
    window_opened_ms: u64,
}

impl Session {
    #[must_use]
    pub const fn new(window_ms: u64) -> Self {
        Self {
            phase: Phase::Idle,
            window_ms,
            window_opened_ms: 0,
        }
    }

    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    pub fn on(&mut self, event: Event, now_ms: u64) -> Action {
        match (self.phase, event) {
            (Phase::Speaking, Event::SpeechStarted | Event::WakeWord) => {
                self.phase = Phase::Listening;
                Action::CancelSynthesis
            }
            (Phase::Idle, Event::WakeWord) | (Phase::FollowUp, Event::SpeechStarted) => {
                self.phase = Phase::Listening;
                Action::StartCapture
            }
            (Phase::Listening, Event::SpeechEnded) => {
                self.phase = Phase::Thinking;
                Action::None
            }
            (Phase::Thinking, Event::ResponseReady) => {
                self.phase = Phase::Speaking;
                Action::StartSynthesis
            }
            (Phase::Speaking, Event::ResponseDone) => {
                self.phase = Phase::FollowUp;
                self.window_opened_ms = now_ms;
                Action::None
            }
            (Phase::FollowUp, Event::Tick)
                if now_ms.saturating_sub(self.window_opened_ms) > self.window_ms =>
            {
                self.phase = Phase::Idle;
                Action::CloseWindow
            }
            _ => Action::None,
        }
    }
}

#[must_use]
pub fn quick_command(text: &str) -> Option<QuickCommand> {
    match text.trim().to_lowercase().trim_end_matches(['.', '!', '?']) {
        "sì" | "si" | "yes" | "oui" | "sí" => Some(QuickCommand::Yes),
        "no" | "non" => Some(QuickCommand::No),
        "aspetta" | "wait" | "attends" | "espera" => Some(QuickCommand::Wait),
        "continua" | "continue" | "continúa" => Some(QuickCommand::Continue),
        _ => None,
    }
}

#[must_use]
pub const fn latency_within_budget(first_syllable_ms: u32, has_gpu: bool) -> bool {
    first_syllable_ms <= if has_gpu { 800 } else { 1_500 }
}
