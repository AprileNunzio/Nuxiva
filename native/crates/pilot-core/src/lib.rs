pub mod crypto;
pub mod error;
pub mod guard;
pub mod owner_lock;
pub mod planner;
pub mod sanitizer;

pub use crypto::SealedKey;
pub use error::{PilotError, PilotResult};
pub use guard::{KillSwitchState, PolicyGate, SecurityContext, is_sensitive_app};
pub use owner_lock::OwnerLock;
pub use planner::{PilotPlan, UiBounds, UiNode, plan_target};
pub use sanitizer::{ScrubReport, sanitize_input, scrub_pii};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_password_and_banking_contexts() {
        let mut gate = PolicyGate::new(5);
        assert!(gate.activate().is_ok());

        let ctx = SecurityContext {
            app_identifier: String::from("com.revolut.app"),
            window_title: String::from("Transfer"),
            focused_is_password: false,
            requires_owner_lock: false,
        };
        assert_eq!(
            gate.authorize_step(&ctx, true),
            Err(PilotError::PolicyDenied(String::from("sensitive_app_blocked")))
        );
        assert_eq!(gate.state(), KillSwitchState::HaltedBySecurity);
    }

    #[test]
    fn scrubs_api_keys_and_otp() {
        let report = scrub_pii("Use key nvapi-1234567890abcdef and otp 482910");
        assert_eq!(report.redacted_count, 2);
        assert!(!report.sanitized_text.contains("nvapi-"));
        assert!(!report.sanitized_text.contains("482910"));
    }

    #[test]
    fn seals_and_opens_payload() {
        let key = SealedKey::generate();
        assert!(key.is_ok());
        if let Ok(k) = key {
            let token = k.seal(b"pilot-session-secret");
            assert!(token.is_ok());
            if let Ok(t) = token {
                let plain = k.open(&t);
                assert!(plain.is_ok());
                if let Ok(p) = plain {
                    assert_eq!(p.as_slice(), b"pilot-session-secret");
                }
            }
        }
    }

    #[test]
    fn plans_accessibility_before_vision() {
        let nodes = vec![UiNode {
            id: String::from("btn_save"),
            role: String::from("button"),
            label: String::from("Save Report"),
            clickable: true,
            is_password: false,
            bounds: UiBounds {
                x: 10,
                y: 20,
                width: 100,
                height: 40,
            },
        }];
        let plan = plan_target("notepad.exe", "Untitled", &nodes, "save");
        assert_eq!(
            plan,
            Ok(PilotPlan::ClickNode {
                node_id: String::from("btn_save"),
                sanitized_label: String::from("Save Report"),
            })
        );
    }
}
