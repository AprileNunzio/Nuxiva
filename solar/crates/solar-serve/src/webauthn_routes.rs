use serde::Deserialize;
use solar_console::{ApiReply, Request};
use solar_domain::SolarError;

use crate::auth_ext::{AuthExt, failure, reply, session_for};
use crate::state;

#[derive(Debug, Deserialize)]
struct NameBody {
    name: String,
}

fn parse<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, SolarError> {
    serde_json::from_slice(body).map_err(|_| SolarError::invalid("solar.error.serve.body"))
}

impl AuthExt {
    pub fn webauthn_route(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        peer: &str,
        now_ms: u64,
    ) -> Option<ApiReply> {
        let route = request.path.strip_prefix("/api/webauthn/")?;
        if request.method == "GET" && route == "status" {
            return Some(reply(
                200,
                format!(
                    r#"{{"enrolled":{},"bootstrap":{}}}"#,
                    self.webauthn.enrolled(),
                    self.bootstrap_open(peer, now_ms)
                ),
            ));
        }
        if request.method != "POST" {
            return None;
        }
        Some(match route {
            "bootstrap/begin" => self.bootstrap_begin(&request.body, peer, now_ms),
            "bootstrap/finish" => self.bootstrap_finish(&request.body, peer, now_ms),
            "invite/check" => self.invite_check(request, now_ms),
            "register/begin" => self.register_begin(request, session_user, now_ms),
            "register/finish" => self.register_finish(request, session_user, now_ms),
            "login/begin" => match self.webauthn.begin_login(self.entropy.as_ref(), now_ms) {
                Ok(options) => reply(200, options),
                Err(e) => failure(&e),
            },
            "login/finish" => self.login_finish(&request.body, now_ms),
            "reauth/begin" | "reauth/finish" => {
                let Some(me) = session_user else {
                    return Some(failure(&SolarError::denied(
                        "solar.error.console.unauthorized",
                    )));
                };
                if route == "reauth/begin" {
                    match self.webauthn.begin_login(self.entropy.as_ref(), now_ms) {
                        Ok(options) => reply(200, options),
                        Err(e) => failure(&e),
                    }
                } else {
                    self.reauth_finish(&request.body, me, now_ms)
                }
            }
            _ => return None,
        })
    }

    fn bootstrap_begin(&mut self, body: &[u8], peer: &str, now_ms: u64) -> ApiReply {
        if !self.bootstrap_open(peer, now_ms) {
            return failure(&SolarError::denied("solar.error.accounts.bootstrap_closed"));
        }
        let parsed: NameBody = match parse(body) {
            Ok(p) => p,
            Err(e) => return failure(&e),
        };
        let admin =
            self.accounts
                .bootstrap_admin(&parsed.name, |_| false, self.entropy.as_ref(), now_ms);
        let id = match admin {
            Ok(id) => id,
            Err(e) => return failure(&e),
        };
        let name = self
            .accounts
            .get(&id)
            .map_or_else(String::new, |u| u.name.clone());
        match self
            .webauthn
            .begin_register(&id, &name, self.entropy.as_ref(), now_ms)
        {
            Ok(options) => reply(200, options),
            Err(e) => failure(&e),
        }
    }

    fn bootstrap_finish(&mut self, body: &[u8], peer: &str, now_ms: u64) -> ApiReply {
        if !self.bootstrap_open(peer, now_ms) {
            return failure(&SolarError::denied("solar.error.accounts.bootstrap_closed"));
        }
        let user = match self.webauthn.finish_register(body, now_ms) {
            Ok(credential) => credential.user.clone(),
            Err(e) => return failure(&e),
        };
        if !self.accounts.is_admin(&user) {
            self.webauthn.remove_user(&user);
            return failure(&SolarError::denied("solar.error.accounts.bootstrap_closed"));
        }
        match self.persist() {
            Ok(()) => {
                self.mark_fresh(&user, now_ms);
                self.log(now_ms, &user, "admin.bootstrap", &user);
                session_for(&user)
            }
            Err(e) => failure(&e),
        }
    }

    fn invite_check(&self, request: &Request, now_ms: u64) -> ApiReply {
        let token = request.invite.as_deref().unwrap_or_default();
        match self.accounts.invited(token, now_ms) {
            Ok(user) => reply(200, format!(r#"{{"name":{}}}"#, json_text(&user.name))),
            Err(e) => failure(&e),
        }
    }

    fn registrant(
        &self,
        request: &Request,
        session_user: Option<&str>,
        now_ms: u64,
    ) -> Result<String, SolarError> {
        if let Some(user) = session_user {
            return Ok(user.to_owned());
        }
        let token = request.invite.as_deref().unwrap_or_default();
        self.accounts.invited(token, now_ms).map(|u| u.id.clone())
    }

    fn register_begin(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        now_ms: u64,
    ) -> ApiReply {
        let user = match self.registrant(request, session_user, now_ms) {
            Ok(user) => user,
            Err(e) => return failure(&e),
        };
        let name = self
            .accounts
            .get(&user)
            .map_or_else(String::new, |u| u.name.clone());
        match self
            .webauthn
            .begin_register(&user, &name, self.entropy.as_ref(), now_ms)
        {
            Ok(options) => reply(200, options),
            Err(e) => failure(&e),
        }
    }

    fn register_finish(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        now_ms: u64,
    ) -> ApiReply {
        let expected = match self.registrant(request, session_user, now_ms) {
            Ok(user) => user,
            Err(e) => return failure(&e),
        };
        let (id, owner) = match self.webauthn.finish_register(&request.body, now_ms) {
            Ok(c) => (c.id.clone(), c.user.clone()),
            Err(e) => return failure(&e),
        };
        if owner != expected {
            self.webauthn.forget(&id);
            return failure(&SolarError::denied("solar.error.accounts.invite"));
        }
        let invited = session_user.is_none();
        if invited {
            let token = request.invite.as_deref().unwrap_or_default();
            if let Err(e) = self.accounts.consume_invite(token, now_ms) {
                self.webauthn.forget(&id);
                return failure(&e);
            }
        }
        self.log(now_ms, &owner, "user.register", &owner);
        match self.persist() {
            Ok(()) if invited => {
                self.mark_fresh(&owner, now_ms);
                session_for(&owner)
            }
            Ok(()) => reply(200, r#"{"ok":true}"#.to_owned()),
            Err(e) => failure(&e),
        }
    }

    fn login_finish(&mut self, body: &[u8], now_ms: u64) -> ApiReply {
        let user = match self.webauthn.finish_login(body, now_ms) {
            Ok(credential) => credential.user.clone(),
            Err(e) => {
                self.log(now_ms, "-", "login.fail", "-");
                return failure(&e);
            }
        };
        if self.accounts.get(&user).is_none() {
            self.log(now_ms, "-", "login.fail", "-");
            return failure(&SolarError::denied("solar.error.accounts.unknown_user"));
        }
        match state::save_credentials(&self.state_dir, self.webauthn.credentials()) {
            Ok(()) => {
                self.mark_fresh(&user, now_ms);
                self.log(now_ms, &user, "login.ok", &user);
                session_for(&user)
            }
            Err(e) => failure(&e),
        }
    }

    fn reauth_finish(&mut self, body: &[u8], me: &str, now_ms: u64) -> ApiReply {
        let user = match self.webauthn.finish_login(body, now_ms) {
            Ok(credential) => credential.user.clone(),
            Err(e) => {
                self.log(now_ms, me, "reauth.fail", "-");
                return failure(&e);
            }
        };
        if user != me {
            self.log(now_ms, me, "reauth.fail", "-");
            return failure(&SolarError::denied("solar.error.accounts.unknown_user"));
        }
        self.mark_fresh(me, now_ms);
        self.log(now_ms, me, "reauth.ok", "-");
        reply(200, r#"{"ok":true}"#.to_owned())
    }
}

fn json_text(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}
