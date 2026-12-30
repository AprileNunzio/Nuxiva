use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use solar_accounts::{Accounts, Bootstrap};
use solar_console::{ApiExtension, ApiReply, AttemptLimiter, Request};
use solar_domain::{Entropy, ErrorKind, SolarError, SolarResult};
use solar_webauthn::WebAuthn;

use crate::apps::SharedApps;
use crate::audit_store;
use crate::services::Services;
use crate::state;

const ATTEMPTS: u32 = 30;
const WINDOW_MS: u64 = 60_000;
pub const FRESH_MS: u64 = 5 * 60 * 1000;

#[derive(Debug)]
pub struct AuthExt {
    pub webauthn: WebAuthn,
    pub accounts: Accounts,
    pub bootstrap: Bootstrap,
    pub entropy: Arc<dyn Entropy>,
    pub limiter: AttemptLimiter,
    pub state_dir: PathBuf,
    pub apps: SharedApps,
    pub services: Services,
    pub fresh: BTreeMap<String, u64>,
    pub fresh_ms: u64,
    pub os: Option<solar_osapi::OsApi>,
}

pub fn reply(status: u16, body: String) -> ApiReply {
    ApiReply {
        status,
        body,
        grant_session: false,
        subject: None,
        revoke: None,
    }
}

pub fn failure(e: &SolarError) -> ApiReply {
    let status = match e.kind() {
        ErrorKind::Limit => 429,
        ErrorKind::Io | ErrorKind::Integrity => 500,
        ErrorKind::Conflict | ErrorKind::Invalid => 400,
        _ => 401,
    };
    reply(status, format!(r#"{{"error":"{}"}}"#, e.key()))
}

pub fn forbidden() -> ApiReply {
    reply(
        403,
        r#"{"error":"solar.error.accounts.admin_only"}"#.to_owned(),
    )
}

pub fn reauth_required() -> ApiReply {
    reply(403, r#"{"error":"solar.error.reauth"}"#.to_owned())
}

pub fn session_for(user: &str) -> ApiReply {
    ApiReply {
        status: 200,
        body: r#"{"ok":true}"#.to_owned(),
        grant_session: true,
        subject: Some(user.to_owned()),
        revoke: None,
    }
}

const GUARDED: [&str; 5] = [
    "/api/users",
    "/api/apps",
    "/api/audit",
    "/api/metrics",
    "/api/tls",
];

fn routed(path: &str) -> bool {
    path.starts_with("/api/webauthn/")
        || path.starts_with("/api/backups")
        || GUARDED
            .iter()
            .any(|p| path == *p || path.strip_prefix(p).is_some_and(|r| r.starts_with('/')))
}

impl AuthExt {
    #[must_use]
    pub fn new(
        webauthn: WebAuthn,
        accounts: Accounts,
        entropy: Arc<dyn Entropy>,
        state_dir: PathBuf,
        apps: SharedApps,
        services: Services,
        now_ms: u64,
    ) -> Self {
        Self {
            webauthn,
            accounts,
            bootstrap: Bootstrap::opened_at(now_ms),
            entropy,
            limiter: AttemptLimiter::new(ATTEMPTS, WINDOW_MS),
            state_dir,
            apps,
            services,
            fresh: BTreeMap::new(),
            fresh_ms: FRESH_MS,
            os: None,
        }
    }

    pub fn persist(&self) -> SolarResult<()> {
        state::save_accounts(&self.state_dir, &self.accounts)?;
        state::save_credentials(&self.state_dir, self.webauthn.credentials())
    }

    pub fn log(&self, now_ms: u64, actor: &str, action: &str, target: &str) {
        audit_store::lock(&self.services.audit).record(now_ms, actor, action, target);
    }

    pub fn mark_fresh(&mut self, user: &str, now_ms: u64) {
        self.fresh.insert(user.to_owned(), now_ms);
    }

    pub fn fresh_for(&self, user: &str, now_ms: u64) -> bool {
        self.fresh
            .get(user)
            .is_some_and(|at| now_ms.saturating_sub(*at) < self.fresh_ms)
    }

    pub fn guard(
        &self,
        user: &str,
        permission: &str,
        sensitive: bool,
        now_ms: u64,
    ) -> Option<ApiReply> {
        if !self.accounts.can(user, permission) {
            return Some(forbidden());
        }
        (sensitive && !self.fresh_for(user, now_ms)).then(reauth_required)
    }

    pub fn admin_enrolled(&self) -> bool {
        self.webauthn
            .credentials()
            .iter()
            .any(|c| self.accounts.is_admin(&c.user))
    }

    pub fn bootstrap_open(&self, peer: &str, now_ms: u64) -> bool {
        !self.admin_enrolled() && self.bootstrap.allows(peer, now_ms)
    }
}

impl ApiExtension for AuthExt {
    fn handle(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        peer: &str,
        now_ms: u64,
    ) -> Option<ApiReply> {
        let path = request.path.as_str();
        if solar_osapi::OsApi::owns(path) {
            return self.os_route(request, session_user, now_ms);
        }
        if !routed(path) {
            return None;
        }
        if request.method == "POST" {
            if let Err(e) = self.limiter.hit(peer, now_ms) {
                return Some(failure(&e));
            }
        }
        if path.starts_with("/api/webauthn/") {
            return self.webauthn_route(request, session_user, peer, now_ms);
        }
        let Some(me) = session_user else {
            return Some(failure(&SolarError::denied(
                "solar.error.console.unauthorized",
            )));
        };
        if path.starts_with("/api/apps") {
            return self.apps_route(request, me, now_ms);
        }
        if path.starts_with("/api/users") {
            return self.users_route(request, me, now_ms);
        }
        self.ops_route(request, me, now_ms)
    }
}
