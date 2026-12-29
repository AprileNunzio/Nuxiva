use std::sync::Arc;

use solar_console::{AttemptLimiter, CsrfGuard};
use solar_domain::{Clock, Entropy};

use crate::accounts::AccountStore;
use crate::audit::AuditLog;
use crate::backup::Backups;
use crate::cookie;
use crate::form;
use crate::handoff::{Handoff, Kind, LINK_PORT};
use crate::http::{Request, Response, parse_head};
use crate::i18n::Locale;
use crate::keys::ServiceKeys;
use crate::links::LinkStore;
use crate::lockout::Lockout;
use crate::metrics::Metrics;
use crate::pages;
use crate::sessions::{ABSOLUTE_MS, SessionStore};
use crate::spec::ServiceSpec;

const LOGIN_ATTEMPTS: u32 = 5;
const LOGIN_WINDOW_MS: u64 = 5 * 60 * 1000;
const REQUEST_LIMIT: u32 = 240;
const COMMAND_LIMIT: u32 = 30;
const REQUEST_WINDOW_MS: u64 = 60 * 1000;

mod commands;

#[derive(Debug)]
pub struct WebApp {
    spec: ServiceSpec,
    accounts: AccountStore,
    sessions: SessionStore,
    csrf: CsrfGuard,
    logins: AttemptLimiter,
    requests: AttemptLimiter,
    commands: AttemptLimiter,
    clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
    hosts: Vec<String>,
    handoff: Option<Handoff>,
    links: Option<LinkStore>,
    audit: Option<AuditLog>,
    lockout: Lockout,
    metrics: Metrics,
    started_ms: u64,
    backups: Option<Backups>,
    data: Option<std::path::PathBuf>,
    audit_key: [u8; 32],
}

impl WebApp {
    #[must_use]
    pub fn new(
        spec: ServiceSpec,
        keys: &ServiceKeys,
        accounts: AccountStore,
        clock: Arc<dyn Clock>,
        entropy: Arc<dyn Entropy>,
    ) -> Self {
        Self {
            spec,
            accounts,
            sessions: SessionStore::new(keys.session),
            csrf: CsrfGuard::new(keys.csrf),
            logins: AttemptLimiter::new(LOGIN_ATTEMPTS, LOGIN_WINDOW_MS),
            requests: AttemptLimiter::new(REQUEST_LIMIT, REQUEST_WINDOW_MS),
            commands: AttemptLimiter::new(COMMAND_LIMIT, REQUEST_WINDOW_MS),
            clock,
            entropy,
            hosts: Vec::new(),
            handoff: None,
            links: None,
            audit: None,
            lockout: Lockout::default(),
            metrics: Metrics::default(),
            started_ms: 0,
            backups: None,
            data: None,
            audit_key: keys.audit,
        }
    }

    #[must_use]
    pub fn with_handoff(mut self, key: [u8; 32], links: LinkStore) -> Self {
        self.handoff = Some(Handoff::new(key));
        self.links = Some(links);
        self
    }

    #[must_use]
    pub fn with_audit(mut self, audit: AuditLog) -> Self {
        self.audit = Some(audit);
        self
    }

    fn note(&mut self, now: u64, event: &str, subject: &str) -> bool {
        self.metrics.event(event);
        match self.audit.as_mut() {
            None => true,
            Some(log) => match log.record(now, event, subject) {
                Ok(()) => true,
                Err(error) => {
                    eprintln!("{}", error.key());
                    false
                }
            },
        }
    }

    #[must_use]
    pub fn with_hosts(mut self, hosts: Vec<String>) -> Self {
        self.hosts = hosts;
        self
    }

    pub fn handle(&mut self, peer: &str, head: &[u8], body: &[u8]) -> Response {
        let now = self.clock.now_ms();
        if self.started_ms == 0 {
            self.started_ms = now;
        }
        let began = std::time::Instant::now();
        let response = self.dispatch(peer, head, body, now);
        let micros = u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.metrics.observe(response.status, micros);
        response
    }

    fn dispatch(&mut self, peer: &str, head: &[u8], body: &[u8], now: u64) -> Response {
        if self.requests.hit(peer, now).is_err() {
            return Response::error(
                429,
                "Too Many Requests",
                "solar.error.services.rate_limited",
            );
        }
        let mut request = match parse_head(head) {
            Ok(request) => request,
            Err(error) => return Response::error(400, "Bad Request", error.key()),
        };
        request.body = body.to_vec();
        self.route(peer, &request, now)
    }

    #[must_use]
    pub fn body_length(head: &[u8]) -> Option<usize> {
        parse_head(head).ok().map(|r| r.length)
    }

    fn locale(request: &Request) -> Locale {
        Locale::pick(request.language.as_deref())
    }

    fn token(&self, request: &Request) -> Option<String> {
        request
            .cookie
            .as_deref()
            .and_then(|header| cookie::read(header, self.spec.cookie))
    }

    fn origin_ok(request: &Request, port: u16) -> bool {
        let Some(host) = request.host.as_deref() else {
            return false;
        };
        if !host.ends_with(&format!(":{port}")) {
            return false;
        }
        match request.origin.as_deref() {
            Some(origin) => origin == format!("https://{host}"),
            None => request.fetch_site.as_deref() == Some("same-origin"),
        }
    }

    fn link_origin_ok(request: &Request, port: u16) -> bool {
        let (Some(host), Some(origin)) = (request.host.as_deref(), request.origin.as_deref())
        else {
            return false;
        };
        let Some((name, host_port)) = host.rsplit_once(':') else {
            return false;
        };
        host_port == port.to_string() && origin == format!("https://{name}:{LINK_PORT}")
    }

    fn host_ok(&self, request: &Request) -> bool {
        if self.hosts.is_empty() {
            return true;
        }
        let Some(host) = request.host.as_deref() else {
            return false;
        };
        let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
        let name = name.trim_matches(['[', ']']);
        self.hosts.iter().any(|allowed| allowed == name)
    }

    fn route(&mut self, peer: &str, request: &Request, now: u64) -> Response {
        if !self.host_ok(request) {
            return Response::error(421, "Misdirected Request", "solar.error.services.host");
        }
        if request.method == "POST" && request.path == "/link/command" {
            return self.command(peer, request, now);
        }
        let entering = request.method == "POST" && request.path == "/enter";
        if entering && !Self::link_origin_ok(request, self.spec.port) {
            return Response::error(403, "Forbidden", "solar.error.services.origin");
        }
        if request.method == "POST" && !entering && !Self::origin_ok(request, self.spec.port) {
            return Response::error(403, "Forbidden", "solar.error.services.origin");
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/health") => Response::json(
                200,
                "OK",
                format!(
                    r#"{{"status":"ok","service":"solar","version":"{}"}}"#,
                    env!("CARGO_PKG_VERSION")
                ),
            ),
            ("GET", "/solar.css") => Response::new(
                200,
                "OK",
                "text/css; charset=utf-8",
                pages::STYLE.to_owned(),
            ),
            ("GET", "/") => self.home(request, now),
            ("POST", "/login") => self.login(peer, request, now),
            ("POST", "/enter") => self.enter(peer, request, now),
            ("POST", "/logout") => self.logout(request, now),
            _ => Response::error(404, "Not Found", "solar.error.services.not_found"),
        }
    }

    fn home(&mut self, request: &Request, now: u64) -> Response {
        let locale = Self::locale(request);
        let session = self
            .token(request)
            .and_then(|token| self.sessions.touch(&token, now));
        if let Some(session) = session {
            return Response::html(pages::dashboard(
                locale,
                &session.user,
                &self.csrf.issue(&session.id),
            ));
        }
        let error = self.accounts.is_empty().then_some("solar.web.error.setup");
        Response::html(pages::login(locale, error))
    }

    fn login(&mut self, peer: &str, request: &Request, now: u64) -> Response {
        let locale = Self::locale(request);
        if self.logins.hit(peer, now).is_err() {
            return Self::denied(429, "Too Many Requests", locale, "solar.web.error.rate");
        }
        let Some(fields) = form::parse(&request.body) else {
            return Self::denied(400, "Bad Request", locale, "solar.web.error.request");
        };
        let user = fields.get("user").map_or("", String::as_str);
        let password = fields.get("password").map_or("", String::as_str);
        if self.lockout.is_locked(user, now) {
            self.note(now, "login.locked", user);
            return Self::denied(429, "Too Many Requests", locale, "solar.web.error.locked");
        }
        if self.accounts.verify(user, password).is_err() {
            self.lockout.failure(user, now);
            self.note(now, "login.fail", user);
            return Self::denied(401, "Unauthorized", locale, "solar.web.error.credentials");
        }
        if !self.note(now, "login.ok", user) {
            return Self::unavailable(locale);
        }
        self.lockout.success(user);
        self.open_session(request, &format!("local:{user}"), user, now, locale)
    }

    fn claims(&mut self, request: &Request, now: u64) -> Option<crate::handoff::Claims> {
        let token = form::parse(&request.body)
            .and_then(|fields| fields.get("token").cloned())
            .or_else(|| String::from_utf8(request.body.clone()).ok())
            .unwrap_or_default();
        self.handoff.as_mut()?.verify(token.trim(), now).ok()
    }

    fn enter(&mut self, peer: &str, request: &Request, now: u64) -> Response {
        let locale = Self::locale(request);
        if self.logins.hit(peer, now).is_err() {
            return Self::denied(429, "Too Many Requests", locale, "solar.web.error.rate");
        }
        let claims = self
            .claims(request, now)
            .filter(|c| c.k == Kind::Enter)
            .filter(|c| self.links.as_ref().is_some_and(|l| l.is_active(&c.uid)));
        let Some(claims) = claims else {
            self.note(now, "enter.denied", "-");
            return Self::denied(401, "Unauthorized", locale, "solar.web.error.credentials");
        };
        if !self.note(now, "enter.ok", &claims.uid) {
            return Self::unavailable(locale);
        }
        self.open_session(request, &claims.uid, &claims.name, now, locale)
    }

    fn command(&mut self, peer: &str, request: &Request, now: u64) -> Response {
        if self.commands.hit(peer, now).is_err() {
            return Response::error(
                429,
                "Too Many Requests",
                "solar.error.services.rate_limited",
            );
        }
        let Some(claims) = self.claims(request, now) else {
            self.note(now, "command.denied", "-");
            return Response::error(401, "Unauthorized", "solar.error.services.handoff");
        };
        if claims.k == Kind::Audit {
            return self.audit_report(now);
        }
        if matches!(claims.k, Kind::Backup | Kind::Restore | Kind::Verify) {
            return self.backup_command(&claims, now);
        }
        if claims.k == Kind::Metrics {
            return self.metrics_report(now);
        }
        let event = match claims.k {
            Kind::Grant => "grant",
            _ => "revoke",
        };
        if claims.k != Kind::Enter && !self.note(now, event, &claims.uid) {
            return Response::error(
                503,
                "Service Unavailable",
                "solar.error.services.audit_write",
            );
        }
        let Some(links) = self.links.as_mut() else {
            return Response::error(401, "Unauthorized", "solar.error.services.handoff");
        };
        let outcome = match claims.k {
            Kind::Grant => links.grant(&claims.uid, &claims.name).map(|()| 0),
            Kind::Revoke => links
                .revoke(&claims.uid)
                .map(|_| self.sessions.end_uid(&claims.uid)),
            Kind::Enter
            | Kind::Audit
            | Kind::Metrics
            | Kind::Backup
            | Kind::Restore
            | Kind::Verify => {
                return Response::error(400, "Bad Request", "solar.error.services.command");
            }
        };
        match outcome {
            Ok(closed) => Response::json(200, "OK", format!(r#"{{"ok":true,"closed":{closed}}}"#)),
            Err(error) => Response::error(500, "Internal Server Error", error.key()),
        }
    }

    fn logout(&mut self, request: &Request, now: u64) -> Response {
        let locale = Self::locale(request);
        let Some(token) = self.token(request) else {
            return Self::denied(401, "Unauthorized", locale, "solar.web.error.credentials");
        };
        let Some(session) = self.sessions.touch(&token, now) else {
            return Self::denied(401, "Unauthorized", locale, "solar.web.error.credentials");
        };
        let sent = form::parse(&request.body)
            .and_then(|fields| fields.get("csrf").cloned())
            .unwrap_or_default();
        if self.csrf.verify(&session.id, &sent).is_err() {
            return Response::error(403, "Forbidden", "solar.error.services.csrf");
        }
        self.sessions.end(&token);
        self.note(now, "logout", &session.user);
        Response::redirect("/").with_cookie(cookie::clear(self.spec.cookie))
    }

    fn open_session(
        &mut self,
        request: &Request,
        uid: &str,
        user: &str,
        now: u64,
        locale: Locale,
    ) -> Response {
        if let Some(old) = self.token(request) {
            self.sessions.end(&old);
        }
        match self.sessions.start(uid, user, now, self.entropy.as_ref()) {
            Ok(started) => {
                if started.evicted > 0 {
                    self.note(now, "session.evicted", uid);
                }
                Response::redirect("/").with_cookie(cookie::set(
                    self.spec.cookie,
                    &started.token,
                    ABSOLUTE_MS / 1000,
                ))
            }
            Err(_) => Self::unavailable(locale),
        }
    }

    fn unavailable(locale: Locale) -> Response {
        Self::denied(
            503,
            "Service Unavailable",
            locale,
            "solar.web.error.request",
        )
    }

    fn metrics_report(&self, now: u64) -> Response {
        let body = serde_json::json!({
            "ok": true,
            "version": env!("CARGO_PKG_VERSION"),
            "uptime_s": now.saturating_sub(self.started_ms) / 1000,
            "sessions": self.sessions.count(),
            "links": self.links.as_ref().map_or(0, LinkStore::active_count),
            "metrics": self.metrics,
        });
        Response::json(200, "OK", body.to_string())
    }

    fn audit_report(&mut self, now: u64) -> Response {
        let Some(log) = self.audit.as_ref() else {
            return Response::error(404, "Not Found", "solar.error.services.not_found");
        };
        let body = log.snapshot(100).map(|(chain, entries)| {
            serde_json::json!({"ok": true, "chain": chain, "entries": entries}).to_string()
        });
        match body {
            Ok(body) => {
                self.note(now, "audit.read", "-");
                Response::json(200, "OK", body)
            }
            Err(error) => Response::error(500, "Internal Server Error", error.key()),
        }
    }

    fn denied(status: u16, reason: &'static str, locale: Locale, key: &str) -> Response {
        let mut response = Response::html(pages::login(locale, Some(key)));
        response.status = status;
        response.reason = reason;
        response
    }
}
