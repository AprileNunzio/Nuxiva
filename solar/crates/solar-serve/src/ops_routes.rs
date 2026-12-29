use serde::Deserialize;
use solar_console::{ApiReply, Request};
use solar_domain::SolarError;

use crate::apps;
use crate::audit_store;
use crate::auth_ext::{AuthExt, failure, reply};
use crate::backup;
use crate::state;

const AUDIT_PAGE: usize = 100;

#[derive(Debug, Deserialize)]
struct RestoreBody {
    name: String,
    key: String,
}

impl AuthExt {
    pub fn ops_route(&mut self, request: &Request, me: &str, now_ms: u64) -> Option<ApiReply> {
        let (method, path) = (request.method.as_str(), request.path.as_str());
        let (permission, sensitive) = match (method, path) {
            ("GET", "/api/audit") => ("audit.read", false),
            ("GET", "/api/metrics" | "/api/tls") => ("metrics.read", false),
            ("POST", "/api/tls/rotate") => ("tls.rotate", true),
            ("GET", "/api/backups") => ("backup.run", false),
            ("POST", "/api/backups/create" | "/api/backups/restore") => ("backup.run", true),
            _ => return None,
        };
        if let Some(denied) = self.guard(me, permission, sensitive, now_ms) {
            return Some(denied);
        }
        Some(match path {
            "/api/audit" => self.audit_view(),
            "/api/metrics" => reply(200, self.services.metrics.snapshot(now_ms).to_string()),
            "/api/tls" => reply(
                200,
                serde_json::json!(self.services.certs.info(now_ms)).to_string(),
            ),
            "/api/tls/rotate" => self.rotate(me, now_ms),
            "/api/backups" => reply(
                200,
                serde_json::json!({ "backups": backup::list(&self.state_dir) }).to_string(),
            ),
            "/api/backups/create" => self.backup_create(me, now_ms),
            _ => self.backup_restore(&request.body, me, now_ms),
        })
    }

    fn audit_view(&self) -> ApiReply {
        let audit = audit_store::lock(&self.services.audit);
        reply(
            200,
            serde_json::json!({ "verdict": audit.verdict(), "entries": audit.recent(AUDIT_PAGE) })
                .to_string(),
        )
    }

    fn rotate(&mut self, me: &str, now_ms: u64) -> ApiReply {
        match self.services.certs.rotate(now_ms) {
            Ok(info) => {
                self.log(now_ms, me, "tls.rotate", &info.generation.to_string());
                reply(200, serde_json::json!(info).to_string())
            }
            Err(e) => failure(&e),
        }
    }

    fn backup_create(&mut self, me: &str, now_ms: u64) -> ApiReply {
        match backup::create(&self.state_dir, &self.entropy, now_ms) {
            Ok(created) => {
                self.log(now_ms, me, "backup.create", &created.name);
                reply(
                    200,
                    serde_json::json!({
                        "name": created.name,
                        "recovery_key": created.recovery_key,
                        "blob": created.blob,
                    })
                    .to_string(),
                )
            }
            Err(e) => failure(&e),
        }
    }

    fn backup_restore(&mut self, body: &[u8], me: &str, now_ms: u64) -> ApiReply {
        let parsed: RestoreBody = match serde_json::from_slice(body) {
            Ok(p) => p,
            Err(_) => return failure(&SolarError::invalid("solar.error.serve.body")),
        };
        match self.restore(&parsed) {
            Ok(()) => {
                self.log(now_ms, me, "backup.restore", &parsed.name);
                reply(200, r#"{"ok":true}"#.to_owned())
            }
            Err(e) => {
                self.log(now_ms, me, "backup.restore_fail", &parsed.name);
                failure(&e)
            }
        }
    }

    fn restore(&mut self, parsed: &RestoreBody) -> Result<(), SolarError> {
        let blob = backup::read(&self.state_dir, &parsed.name)?;
        let payload = backup::open(&blob, &parsed.key, &self.entropy)?;
        let accounts = payload
            .files
            .get(state::ACCOUNTS)
            .map(|raw| state::parse_accounts(raw.as_bytes()))
            .transpose()?
            .unwrap_or_default();
        let credentials = payload
            .files
            .get(state::CREDENTIALS)
            .map(|raw| state::parse_credentials(raw.as_bytes()))
            .transpose()?
            .unwrap_or_default();
        let states = payload
            .files
            .get("apps.json")
            .map(|raw| apps::parse_states(raw.as_bytes()))
            .transpose()?;
        if accounts.admins() == 0 {
            return Err(SolarError::invalid("solar.error.backup.no_admin"));
        }
        self.accounts = accounts;
        self.webauthn.replace_credentials(credentials);
        self.persist()?;
        if let Some(states) = states {
            apps::apply_states(&self.apps, &states);
            apps::save(&self.state_dir, &self.apps)?;
        }
        self.fresh.clear();
        Ok(())
    }
}
