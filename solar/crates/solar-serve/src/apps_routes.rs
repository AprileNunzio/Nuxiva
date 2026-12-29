use serde::Deserialize;
use solar_console::{ApiReply, Request};
use solar_domain::SolarError;

use crate::apps::{self, CONSOLE};
use crate::auth_ext::{AuthExt, failure, forbidden, reauth_required, reply};

#[derive(Debug, Deserialize)]
struct IdBody {
    id: String,
}

impl AuthExt {
    pub fn apps_route(&mut self, request: &Request, me: &str, now_ms: u64) -> Option<ApiReply> {
        if request.method == "GET" && request.path == "/api/apps" {
            let list = apps::lock(&self.apps).list();
            return Some(reply(200, serde_json::json!({ "apps": list }).to_string()));
        }
        if request.method != "POST" {
            return None;
        }
        let Ok(parsed) = serde_json::from_slice::<IdBody>(&request.body) else {
            return Some(failure(&SolarError::invalid("solar.error.serve.body")));
        };
        let action = match request.path.as_str() {
            "/api/apps/start" => "app.start",
            "/api/apps/stop" => "app.stop",
            _ => return None,
        };
        if !self.accounts.can_control_app(me, &parsed.id) {
            return Some(forbidden());
        }
        if !self.fresh_for(me, now_ms) {
            return Some(reauth_required());
        }
        let outcome = {
            let mut registry = apps::lock(&self.apps);
            if action == "app.stop" && parsed.id == CONSOLE {
                Err(SolarError::conflict("solar.error.apps.core"))
            } else if action == "app.start" {
                registry.start(&parsed.id)
            } else {
                registry.stop(&parsed.id)
            }
        };
        Some(
            match outcome.and_then(|()| apps::save(&self.state_dir, &self.apps)) {
                Ok(()) => {
                    self.log(now_ms, me, action, &parsed.id);
                    reply(200, r#"{"ok":true}"#.to_owned())
                }
                Err(e) => failure(&e),
            },
        )
    }
}
