pub mod audit;
pub mod crypto;
pub mod error;
pub mod guard;
pub mod macro_distill;
pub mod owner_lock;
pub mod pairing;
pub mod planner;
pub mod proactivity;
pub mod sanitizer;

pub use audit::{AuditEntry, AuditLedger};
pub use crypto::SealedKey;
pub use error::{PilotError, PilotResult};
pub use guard::{KillSwitchState, PolicyGate, SecurityContext, is_sensitive_app};
pub use macro_distill::{DistilledMacro, MacroDistiller, MacroStep};
pub use owner_lock::OwnerLock;
pub use pairing::{PairingTicket, issue_pairing_ticket, verify_pairing_ticket};
pub use planner::{PilotPlan, UiBounds, UiNode, plan_target};
pub use proactivity::{AmbientEvent, ProactivityArbiter, ProactivityDecision, UrgencyLevel};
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
            Err(PilotError::PolicyDenied(String::from(
                "sensitive_app_blocked"
            )))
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

    #[test]
    fn distills_and_replays_zero_token_macro() {
        let mut distiller = MacroDistiller::new(2);
        let step = MacroStep {
            app_identifier: String::from("vlc.exe"),
            node_id: String::from("btn_play"),
            action: String::from("click"),
        };
        let first = distiller.record_confirmed("Movie Time", vec![step.clone()]);
        assert!(first.is_ok());
        assert!(distiller.match_promoted("movie time").is_none());

        let second = distiller.record_confirmed("movie time", vec![step]);
        assert!(second.is_ok());
        assert!(distiller.match_promoted("MOVIE TIME").is_some());
    }

    #[test]
    fn verifies_and_rejects_expired_qr_pairing() {
        let secret = [7u8; 32];
        let ticket = issue_pairing_ticket(&secret, "node-home-01", 1_000_000, 30_000);
        assert!(ticket.is_ok());
        if let Ok(t) = ticket {
            assert!(verify_pairing_ticket(&secret, &t, 1_010_000).is_ok());
            assert_eq!(
                verify_pairing_ticket(&secret, &t, 1_050_000),
                Err(PilotError::PolicyDenied(String::from(
                    "pairing_ticket_expired"
                )))
            );
        }
    }

    #[test]
    fn arbitrates_proactivity_and_verifies_audit_chain() {
        let mut arbiter = ProactivityArbiter::new(60, 10_000);
        arbiter.set_quiet_hours(true);
        let normal_event = AmbientEvent {
            source: String::from("cam.front"),
            summary: String::from("Courier arrived"),
            urgency: UrgencyLevel::Normal,
            relevance_score: 85,
            timestamp_ms: 50_000,
        };
        assert_eq!(
            arbiter.evaluate(&normal_event),
            Ok(ProactivityDecision::ShowWidgetOnly)
        );

        let mut ledger = AuditLedger::new();
        assert!(
            ledger
                .append("owner", "click btn_save with 482910", 50_000)
                .is_ok()
        );
        assert!(ledger.append("pilot", "open settings", 51_000).is_ok());
        assert!(ledger.verify_chain());
        assert!(
            ledger
                .entries()
                .first()
                .is_some_and(|e| !e.action.contains("482910"))
        );
    }
}
