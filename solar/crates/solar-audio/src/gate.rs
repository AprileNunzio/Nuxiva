use solar_domain::{SolarError, SolarResult};
use solar_node::NodeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Idle,
    Streaming,
}

#[derive(Debug)]
pub struct AudioGate {
    node: NodeId,
    state: GateState,
    muted: bool,
    indicator: bool,
    frames: u64,
}

impl AudioGate {
    #[must_use]
    pub const fn new(node: NodeId) -> Self {
        Self {
            node,
            state: GateState::Idle,
            muted: false,
            indicator: false,
            frames: 0,
        }
    }

    pub const fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if muted {
            self.state = GateState::Idle;
            self.indicator = false;
        }
    }

    pub fn open(&mut self, winner: NodeId) -> SolarResult<()> {
        if self.muted {
            return Err(SolarError::denied("solar.error.audio.muted"));
        }
        if winner != self.node {
            return Err(SolarError::denied("solar.error.audio.not_winner"));
        }
        self.state = GateState::Streaming;
        self.indicator = true;
        Ok(())
    }

    pub const fn close(&mut self) {
        self.state = GateState::Idle;
        self.indicator = false;
    }

    pub fn push_frame(&mut self) -> SolarResult<u64> {
        if self.state != GateState::Streaming || !self.indicator || self.muted {
            return Err(SolarError::denied("solar.error.audio.closed"));
        }
        self.frames = self.frames.saturating_add(1);
        Ok(self.frames)
    }

    #[must_use]
    pub const fn state(&self) -> GateState {
        self.state
    }

    #[must_use]
    pub const fn indicator(&self) -> bool {
        self.indicator
    }
}
