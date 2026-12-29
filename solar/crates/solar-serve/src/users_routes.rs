use serde::Deserialize;
use solar_accounts::Role;
use solar_console::{ApiReply, Request};
use solar_domain::SolarError;

use crate::auth_ext::{AuthExt, failure, forbidden, reply};

#[derive(Debug, Deserialize)]
struct CreateBody {
    name: String,
    role: Role,
}

#[derive(Debug, Deserialize)]
struct IdBody {
    id: String,
}

#[derive(Debug, Deserialize)]
struct PermissionsBody {
    id: String,
    permissions: Vec<String>,
}

fn parse<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, SolarError> {
    serde_json::from_slice(body).map_err(|_| SolarError::invalid("solar.error.serve.body"))
}

impl AuthExt {
    pub fn users_route(&mut self, request: &Request, me: &str, now_ms: u64) -> Option<ApiReply> {
        let (method, path) = (request.method.as_str(), request.path.as_str());
        if method == "GET" && path == "/api/users/me" {
            return Some(self.me(me));
        }
        let read = method == "GET" && path == "/api/users";
        if let Some(denied) = self.guard(me, "users.manage", !read, now_ms) {
            return Some(denied);
        }
        Some(match (method, path) {
            ("GET", "/api/users") => self.list(me, now_ms),
            ("POST", "/api/users") => self.create(&request.body, me, now_ms),
            ("POST", "/api/users/invite") => self.invite(&request.body, me, now_ms),
            ("POST", "/api/users/delete") => self.delete(&request.body, me, now_ms),
            ("POST", "/api/users/permissions") => self.permissions(&request.body, me, now_ms),
            _ => return None,
        })
    }

    fn me(&self, me: &str) -> ApiReply {
        match self.accounts.get(me) {
            Some(user) => reply(
                200,
                serde_json::json!({ "id": user.id, "name": user.name, "role": user.role, "permissions": user.permissions })
                    .to_string(),
            ),
            None => failure(&SolarError::denied("solar.error.accounts.unknown_user")),
        }
    }

    fn list(&self, me: &str, now_ms: u64) -> ApiReply {
        let users = self.accounts.list(|id| self.webauthn.devices(id), now_ms);
        reply(
            200,
            serde_json::json!({ "me": me, "users": users }).to_string(),
        )
    }

    fn create(&mut self, body: &[u8], me: &str, now_ms: u64) -> ApiReply {
        let parsed: CreateBody = match parse(body) {
            Ok(p) => p,
            Err(e) => return failure(&e),
        };
        if parsed.role == Role::Admin && !self.accounts.is_admin(me) {
            return forbidden();
        }
        let created =
            self.accounts
                .create_user(&parsed.name, parsed.role, self.entropy.as_ref(), now_ms);
        match created {
            Ok((id, token)) => {
                self.log(now_ms, me, "user.create", &id);
                self.persisted(&serde_json::json!({ "id": id, "invite": token }))
            }
            Err(e) => failure(&e),
        }
    }

    fn invite(&mut self, body: &[u8], me: &str, now_ms: u64) -> ApiReply {
        let parsed: IdBody = match parse(body) {
            Ok(p) => p,
            Err(e) => return failure(&e),
        };
        match self
            .accounts
            .issue_invite(&parsed.id, self.entropy.as_ref(), now_ms)
        {
            Ok(token) => {
                self.log(now_ms, me, "user.invite", &parsed.id);
                self.persisted(&serde_json::json!({ "id": parsed.id, "invite": token }))
            }
            Err(e) => failure(&e),
        }
    }

    fn delete(&mut self, body: &[u8], me: &str, now_ms: u64) -> ApiReply {
        let parsed: IdBody = match parse(body) {
            Ok(p) => p,
            Err(e) => return failure(&e),
        };
        if self.accounts.is_admin(&parsed.id) && !self.accounts.is_admin(me) {
            return forbidden();
        }
        if let Err(e) = self.accounts.delete_user(&parsed.id) {
            return failure(&e);
        }
        self.webauthn.remove_user(&parsed.id);
        self.log(now_ms, me, "user.delete", &parsed.id);
        let mut done = self.persisted(&serde_json::json!({ "ok": true }));
        done.revoke = Some(parsed.id);
        done
    }

    fn permissions(&mut self, body: &[u8], me: &str, now_ms: u64) -> ApiReply {
        if !self.accounts.is_admin(me) {
            return forbidden();
        }
        let parsed: PermissionsBody = match parse(body) {
            Ok(p) => p,
            Err(e) => return failure(&e),
        };
        if let Err(e) = self
            .accounts
            .set_permissions(&parsed.id, &parsed.permissions)
        {
            return failure(&e);
        }
        self.log(now_ms, me, "user.permissions", &parsed.id);
        self.persisted(&serde_json::json!({ "ok": true }))
    }

    fn persisted(&self, body: &serde_json::Value) -> ApiReply {
        match self.persist() {
            Ok(()) => reply(200, body.to_string()),
            Err(e) => failure(&e),
        }
    }
}
