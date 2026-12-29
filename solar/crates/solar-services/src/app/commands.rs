use std::sync::Arc;

use super::WebApp;
use crate::accounts::AccountStore;
use crate::audit::AuditLog;
use crate::backup::{Backups, valid_name};
use crate::handoff::{Claims, Kind};
use crate::http::Response;
use crate::keys::ServiceKeys;
use crate::links::LinkStore;

impl WebApp {
    #[must_use]
    pub fn with_backup(mut self, data: std::path::PathBuf, keys: &ServiceKeys) -> Option<Self> {
        let backups = Backups::new(
            data.clone(),
            keys.backup,
            keys.audit,
            Arc::clone(&self.entropy),
        )
        .ok()?;
        self.backups = Some(backups);
        self.data = Some(data);
        self.audit_key = keys.audit;
        Some(self)
    }

    pub(super) fn backup_command(&mut self, claims: &Claims, now: u64) -> Response {
        let Some(backups) = self.backups.as_ref() else {
            return Response::error(404, "Not Found", "solar.error.services.not_found");
        };
        if claims.k != Kind::Backup && !valid_name(&claims.uid) {
            return Response::error(400, "Bad Request", "solar.error.services.backup_name");
        }
        let result = match claims.k {
            Kind::Backup => backups.create(now).and_then(|name| {
                backups
                    .list()
                    .map(|all| serde_json::json!({"ok": true, "created": name, "backups": all}))
            }),
            Kind::Verify => backups
                .check(&claims.uid)
                .map(|proof| serde_json::json!({"ok": true, "proof": proof})),
            _ => backups.apply(&claims.uid, now).map(
                |safety| serde_json::json!({"ok": true, "restored": claims.uid, "safety": safety}),
            ),
        };
        let event = match claims.k {
            Kind::Backup => "backup.create",
            Kind::Verify => "backup.verify",
            _ => "backup.restore",
        };
        match result {
            Ok(body) => {
                if claims.k == Kind::Restore && !self.reload(now) {
                    return Response::error(
                        500,
                        "Internal Server Error",
                        "solar.error.services.backup_reload",
                    );
                }
                self.note(now, event, &claims.uid);
                Response::json(200, "OK", body.to_string())
            }
            Err(error) => {
                self.note(now, "backup.failed", event);
                let status = match error.kind() {
                    solar_domain::ErrorKind::NotFound => (404, "Not Found"),
                    solar_domain::ErrorKind::Integrity => (422, "Unprocessable Entity"),
                    _ => (500, "Internal Server Error"),
                };
                Response::error(status.0, status.1, error.key())
            }
        }
    }

    fn reload(&mut self, _now: u64) -> bool {
        let Some(dir) = self.data.clone() else {
            return false;
        };
        let accounts = AccountStore::open(&dir, self.entropy.as_ref());
        let links = LinkStore::open(&dir);
        let audit = AuditLog::open(&dir, self.audit_key);
        match (accounts, links, audit) {
            (Ok(accounts), Ok(links), Ok(audit)) => {
                self.accounts = accounts;
                if self.links.is_some() {
                    self.links = Some(links);
                }
                self.audit = Some(audit);
                self.sessions.clear();
                true
            }
            _ => false,
        }
    }
}
