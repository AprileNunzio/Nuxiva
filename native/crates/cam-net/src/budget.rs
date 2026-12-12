use std::cell::Cell;

use nuxiva_cam_proto::{CamError, CamResult};

#[derive(Debug)]
pub struct AuthBudget {
    left: Cell<u8>,
}

impl AuthBudget {
    #[must_use]
    pub const fn new(attempts: u8) -> Self {
        Self {
            left: Cell::new(attempts),
        }
    }

    pub fn ensure(&self) -> CamResult<()> {
        if self.left.get() == 0 {
            Err(CamError::AuthLocked)
        } else {
            Ok(())
        }
    }

    pub fn record_failure(&self) {
        self.left.set(self.left.get().saturating_sub(1));
    }

    #[must_use]
    pub fn remaining(&self) -> u8 {
        self.left.get()
    }
}
