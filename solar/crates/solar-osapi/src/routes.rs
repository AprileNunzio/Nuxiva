use serde::Deserialize;
use solar_console::{ApiExtension, ApiReply, Request};
use solar_domain::{SolarError, SolarResult};
use solar_profile::Profile;
use solar_settings::{Settings, Value};
use solar_vfs::{Access, Principal, VfsPath, decide};

use crate::directory::{Directory, Identity};
use crate::reply::{failure, json, unauthorized};
use crate::storage::ProfileStorage;

const PREFIX: &str = "/api/v1/";

#[derive(Debug, Deserialize)]
struct SettingId {
    id: String,
}

#[derive(Debug, Deserialize)]
struct SettingSet {
    id: String,
    value: Value,
}

#[derive(Debug, Deserialize)]
struct AccessCheck {
    path: String,
    access: Access,
}

#[derive(Debug)]
pub struct OsApi {
    directory: Box<dyn Directory>,
    profiles: Box<dyn ProfileStorage>,
    settings: Settings,
}

fn parse<'a, T: Deserialize<'a>>(body: &'a [u8]) -> SolarResult<T> {
    serde_json::from_slice(body).map_err(|_| SolarError::invalid("solar.error.osapi.body"))
}

impl OsApi {
    #[must_use]
    pub fn new(
        directory: Box<dyn Directory>,
        profiles: Box<dyn ProfileStorage>,
        settings: Settings,
    ) -> Self {
        Self {
            directory,
            profiles,
            settings,
        }
    }

    fn session(who: &Identity) -> ApiReply {
        json(
            200,
            &serde_json::json!({
                "user": who.id,
                "name": who.name,
                "role": if who.admin { "admin" } else { "user" },
                "capabilities": if who.admin { vec!["*".to_owned()] } else { who.capabilities.clone() },
                "nodes": Vec::<String>::new(),
            }),
        )
    }

    pub fn respond(&mut self, who: &Identity, request: &Request, now_ms: u64) -> Option<ApiReply> {
        let outcome = self.dispatch(who, request, now_ms)?;
        Some(outcome.unwrap_or_else(|e| failure(&e)))
    }

    #[must_use]
    pub fn public(request: &Request) -> Option<ApiReply> {
        (request.method == "GET" && request.path == "/api/v1/identity").then(|| {
            json(
                200,
                &serde_json::json!({ "assistant_name": "Nuxiva", "wake_phrases": ["nuxiva"] }),
            )
        })
    }

    #[must_use]
    pub fn owns(path: &str) -> bool {
        path.starts_with(PREFIX)
    }

    fn get_profile(&self, who: &Identity) -> SolarResult<ApiReply> {
        let profile = match self.profiles.load(&who.id)? {
            Some(bytes) => Profile::from_json(&bytes)?,
            None => Profile::default(),
        };
        Ok(json(200, &profile))
    }

    fn set_profile(&mut self, who: &Identity, body: &[u8]) -> SolarResult<ApiReply> {
        let profile = Profile::from_json(body)?;
        self.profiles.save(&who.id, profile.to_json()?)?;
        Ok(json(200, &profile))
    }

    fn user_scoped(&self, id: &str, who: &Identity) -> Option<String> {
        self.settings
            .get(id, Some(&who.id))
            .is_ok()
            .then(|| who.id.clone())
    }

    fn get_setting(&self, who: &Identity, body: &[u8]) -> SolarResult<ApiReply> {
        let req: SettingId = parse(body)?;
        let owner = self.user_scoped(&req.id, who);
        let value = self.settings.get(&req.id, owner.as_deref())?;
        Ok(json(200, &value))
    }

    fn set_setting(&mut self, who: &Identity, body: &[u8], now_ms: u64) -> SolarResult<ApiReply> {
        let req: SettingSet = parse(body)?;
        let owner = self.user_scoped(&req.id, who);
        let caps = who_caps(who);
        let change =
            self.settings
                .set(&req.id, owner.as_deref(), req.value, &who.id, &caps, now_ms)?;
        Ok(json(200, &change))
    }

    fn check(who: &Identity, body: &[u8]) -> SolarResult<ApiReply> {
        let req: AccessCheck = parse(body)?;
        let path = VfsPath::parse(&req.path)?;
        let principal = Principal::User {
            id: who.id.clone(),
            admin: who.admin,
            groups: who.groups.clone(),
        };
        decide(&principal, &path, req.access)?;
        Ok(json(200, &serde_json::json!({ "allowed": true })))
    }

    fn dispatch(
        &mut self,
        who: &Identity,
        request: &Request,
        now_ms: u64,
    ) -> Option<SolarResult<ApiReply>> {
        let route = request.path.strip_prefix(PREFIX)?;
        Some(match (request.method.as_str(), route) {
            ("GET", "session") => Ok(Self::session(who)),
            ("GET", "profile") => self.get_profile(who),
            ("POST", "profile") => self.set_profile(who, &request.body),
            ("POST", "settings/get") => self.get_setting(who, &request.body),
            ("POST", "settings/set") => self.set_setting(who, &request.body, now_ms),
            ("POST", "vfs/check") => Self::check(who, &request.body),
            _ => Err(SolarError::not_found("solar.error.osapi.route")),
        })
    }
}

fn who_caps(who: &Identity) -> Vec<String> {
    if who.admin {
        vec!["*".to_owned()]
    } else {
        who.capabilities.clone()
    }
}

impl ApiExtension for OsApi {
    fn handle(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        _peer: &str,
        now_ms: u64,
    ) -> Option<ApiReply> {
        if !request.path.starts_with(PREFIX) {
            return None;
        }
        if let Some(open) = Self::public(request) {
            return Some(open);
        }
        let Some(user) = session_user else {
            return Some(unauthorized());
        };
        let Some(who) = self.directory.identity(user) else {
            return Some(unauthorized());
        };
        self.respond(&who, request, now_ms)
    }
}
