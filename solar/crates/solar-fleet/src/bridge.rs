use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeKind {
    Cad,
    Model3d,
    Android,
    Web,
    Ecommerce,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditStage {
    Idle,
    WorkingCopy,
    Previewed,
    Confirmed,
    Applied,
}

#[derive(Debug, Clone, Copy)]
pub struct SafeEdit {
    kind: BridgeKind,
    stage: EditStage,
}

impl SafeEdit {
    #[must_use]
    pub const fn new(kind: BridgeKind) -> Self {
        Self {
            kind,
            stage: EditStage::Idle,
        }
    }

    #[must_use]
    pub const fn kind(self) -> BridgeKind {
        self.kind
    }

    #[must_use]
    pub const fn stage(self) -> EditStage {
        self.stage
    }

    pub fn advance(&mut self, to: EditStage) -> SolarResult<()> {
        let allowed = matches!(
            (self.stage, to),
            (EditStage::Idle, EditStage::WorkingCopy)
                | (EditStage::WorkingCopy, EditStage::Previewed)
                | (EditStage::Previewed, EditStage::Confirmed)
                | (EditStage::Confirmed, EditStage::Applied)
                | (_, EditStage::Idle)
        );
        if allowed {
            self.stage = to;
            Ok(())
        } else {
            Err(SolarError::denied("solar.error.bridge.stage_skipped"))
        }
    }
}
