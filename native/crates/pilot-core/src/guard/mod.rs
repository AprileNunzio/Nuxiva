use serde::{Deserialize, Serialize};

use crate::error::{PilotError, PilotResult};

const DENIED_PACKAGES: &[&str] = &[
    "keepass",
    "1password",
    "bitwarden",
    "lastpass",
    "dashlane",
    "paypal",
    "revolut",
    "stripe",
    "intesa",
    "unicredit",
    "fineco",
    "poste",
    "banking",
    "wallet",
    "authenticator",
    "com.android.vending",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KillSwitchState {
    Idle,
    Active,
    HaltedByUser,
    HaltedBySecurity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityContext {
    pub app_identifier: String,
    pub window_title: String,
    pub focused_is_password: bool,
    pub requires_owner_lock: bool,
}

#[derive(Debug, Clone)]
pub struct PolicyGate {
    state: KillSwitchState,
    max_actions_per_session: u32,
    actions_executed: u32,
}

impl PolicyGate {
    #[must_use]
    pub fn new(max_actions_per_session: u32) -> Self {
        Self {
            state: KillSwitchState::Idle,
            max_actions_per_session: max_actions_per_session.max(1),
            actions_executed: 0,
        }
    }

    #[must_use]
    pub fn state(&self) -> KillSwitchState {
        self.state
    }

    #[must_use]
    pub fn actions_remaining(&self) -> u32 {
        self.max_actions_per_session
            .saturating_sub(self.actions_executed)
    }

    pub fn activate(&mut self) -> PilotResult<()> {
        if self.state == KillSwitchState::HaltedBySecurity {
            return Err(PilotError::PolicyDenied(String::from(
                "security_halt_requires_reset",
            )));
        }
        self.state = KillSwitchState::Active;
        self.actions_executed = 0;
        Ok(())
    }

    pub fn halt_by_user(&mut self) {
        self.state = KillSwitchState::HaltedByUser;
    }

    pub fn halt_by_security(&mut self) {
        self.state = KillSwitchState::HaltedBySecurity;
    }

    pub fn reset(&mut self) {
        self.state = KillSwitchState::Idle;
        self.actions_executed = 0;
    }

    pub fn authorize_step(
        &mut self,
        ctx: &SecurityContext,
        owner_verified: bool,
    ) -> PilotResult<()> {
        if self.state != KillSwitchState::Active {
            return Err(PilotError::KillSwitchActive);
        }
        if ctx.requires_owner_lock && !owner_verified {
            return Err(PilotError::OwnerLockRequired);
        }
        if ctx.focused_is_password {
            self.halt_by_security();
            return Err(PilotError::PolicyDenied(String::from(
                "password_field_blocked",
            )));
        }
        if is_sensitive_app(&ctx.app_identifier, &ctx.window_title) {
            self.halt_by_security();
            return Err(PilotError::PolicyDenied(String::from(
                "sensitive_app_blocked",
            )));
        }
        if self.actions_executed >= self.max_actions_per_session {
            return Err(PilotError::RateLimitExceeded);
        }
        self.actions_executed = self.actions_executed.saturating_add(1);
        Ok(())
    }
}

#[must_use]
pub fn is_sensitive_app(app_id: &str, window_title: &str) -> bool {
    let app_lower = app_id.to_ascii_lowercase();
    let title_lower = window_title.to_ascii_lowercase();
    DENIED_PACKAGES
        .iter()
        .any(|needle| app_lower.contains(needle) || title_lower.contains(needle))
}
