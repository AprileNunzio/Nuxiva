use std::collections::BTreeMap;

use solar_domain::{Entropy, SolarError, SolarResult};

use crate::assets::{AssetSource, WidgetSource};
use crate::ext::{ApiExtension, ApiReply};
use crate::http::{Request, parse_request, render, render_bytes, render_typed};
use crate::server::{Console, Handler};

const SESSION_TTL_MS: u64 = 15 * 60 * 1000;
const MAX_SESSIONS: usize = 16;

pub trait NodeSource: core::fmt::Debug + Send + Sync {
    fn nodes_json(&self) -> String;
}

#[derive(Debug, Default)]
pub struct AdminAuth {
    sessions: BTreeMap<String, (u64, String)>,
}

impl AdminAuth {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn issue_session(
        &mut self,
        subject: &str,
        entropy: &dyn Entropy,
        now_ms: u64,
    ) -> SolarResult<String> {
        self.sessions.retain(|_, (expiry, _)| *expiry > now_ms);
        if self.sessions.len() >= MAX_SESSIONS {
            return Err(SolarError::limit("solar.error.console.sessions_full"));
        }
        let mut raw = [0u8; 32];
        entropy.fill(&mut raw)?;
        let token = blake3::Hash::from_bytes(raw).to_hex().to_string();
        self.sessions.insert(
            token.clone(),
            (now_ms.saturating_add(SESSION_TTL_MS), subject.to_owned()),
        );
        Ok(token)
    }

    #[must_use]
    pub fn valid(&self, session: &str, now_ms: u64) -> bool {
        self.subject(session, now_ms).is_some()
    }

    #[must_use]
    pub fn subject(&self, session: &str, now_ms: u64) -> Option<&str> {
        self.sessions
            .get(session)
            .filter(|(expiry, _)| *expiry > now_ms)
            .map(|(_, subject)| subject.as_str())
    }

    pub fn revoke_subject(&mut self, subject: &str) {
        self.sessions.retain(|_, (_, s)| s != subject);
    }

    pub fn logout(&mut self, session: &str) {
        self.sessions.remove(session);
    }
}

#[derive(Debug)]
pub struct AdminConsole {
    pub inner: Console,
    pub auth: AdminAuth,
    pub nodes: Box<dyn NodeSource>,
    pub widgets: Box<dyn WidgetSource>,
    pub assets: Box<dyn AssetSource>,
    pub entropy: Box<dyn Entropy>,
    pub ext: Box<dyn ApiExtension>,
}

impl AdminConsole {
    fn authorized(&self, request: &Request, now_ms: u64) -> bool {
        request
            .session
            .as_deref()
            .is_some_and(|s| self.auth.valid(s, now_ms))
    }
}

impl AdminConsole {
    fn extension(&mut self, request: &Request, peer: &str, now_ms: u64) -> Option<Vec<u8>> {
        let subject = request
            .session
            .as_deref()
            .and_then(|s| self.auth.subject(s, now_ms))
            .map(str::to_owned);
        let reply = self.ext.handle(request, subject.as_deref(), peer, now_ms)?;
        Some(self.finish(&reply, now_ms))
    }

    fn finish(&mut self, reply: &ApiReply, now_ms: u64) -> Vec<u8> {
        let status_text = match reply.status {
            200 => "OK",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            429 => "Too Many Requests",
            _ => "Error",
        };
        if let Some(subject) = reply.revoke.as_deref() {
            self.auth.revoke_subject(subject);
        }
        if !reply.grant_session || reply.status != 200 {
            return render(reply.status, status_text, &reply.body);
        }
        match self.auth.issue_session(
            reply.subject.as_deref().unwrap_or_default(),
            self.entropy.as_ref(),
            now_ms,
        ) {
            Ok(token) => {
                let csrf = self.inner.csrf.issue(&token);
                render(
                    200,
                    "OK",
                    &format!(r#"{{"session":"{token}","csrf":"{csrf}"}}"#),
                )
            }
            Err(e) => render(
                429,
                "Too Many Requests",
                &format!(r#"{{"error":"{}"}}"#, e.key()),
            ),
        }
    }

    fn static_reply(&self, request: &Request) -> Option<Vec<u8>> {
        if request.method != "GET" || request.path.starts_with("/api/") {
            return None;
        }
        if let Some(asset) = self.assets.asset(&request.path) {
            return Some(render_typed(200, "OK", asset.content_type, asset.body));
        }
        match self.assets.bytes_asset(&request.path) {
            Ok(Some(asset)) => Some(render_bytes(
                asset.content_type,
                &asset.body,
                asset.immutable,
            )),
            Ok(None) => None,
            Err(e) => Some(render(
                500,
                "Internal Server Error",
                &format!(r#"{{"error":"{}"}}"#, e.key()),
            )),
        }
    }
}

impl Handler for AdminConsole {
    fn handle(&mut self, peer: &str, now_ms: u64, head: &[u8]) -> Vec<u8> {
        if self.inner.limiter.hit(peer, now_ms).is_err() {
            return render(
                429,
                "Too Many Requests",
                r#"{"error":"solar.error.console.rate_limited"}"#,
            );
        }
        let Ok(request) = parse_request(head) else {
            return self.inner.handle(peer, now_ms, head);
        };
        if let Some(reply) = self.static_reply(&request) {
            return reply;
        }
        if !request.path.starts_with("/api/") {
            return self.inner.handle(peer, now_ms, head);
        }
        if let Some(reply) = self.extension(&request, peer, now_ms) {
            return reply;
        }
        if !self.authorized(&request, now_ms) {
            return render(
                401,
                "Unauthorized",
                r#"{"error":"solar.error.console.unauthorized"}"#,
            );
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/nodes") => render(200, "OK", &self.nodes.nodes_json()),
            ("GET", "/api/widgets") => render(200, "OK", &self.widgets.widgets_json(now_ms)),
            ("GET", "/api/data") => render(200, "OK", &self.widgets.data_json(now_ms)),
            _ => render(
                404,
                "Not Found",
                r#"{"error":"solar.error.console.not_found"}"#,
            ),
        }
    }
}
