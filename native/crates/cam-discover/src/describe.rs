use std::cell::RefCell;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use nuxiva_cam_net::{AuthBudget, Target};
use nuxiva_cam_onvif::digest::{self, Challenge};
use nuxiva_cam_proto::{CamError, CamResult};

use crate::rtsp::{Rtsp, RtspReply};
use crate::sdp::{self, Sdp};
use crate::uri;

pub struct Describer<'a, R: Rtsp> {
    rtsp: &'a R,
    target: Target,
    credentials: Option<(&'a str, &'a str)>,
    budget: &'a AuthBudget,
    allow_basic: bool,
    cached: RefCell<Option<Challenge>>,
}

impl<R: Rtsp> std::fmt::Debug for Describer<'_, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Describer")
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}

impl<'a, R: Rtsp> Describer<'a, R> {
    pub fn new(
        rtsp: &'a R,
        target: Target,
        credentials: Option<(&'a str, &'a str)>,
        budget: &'a AuthBudget,
        allow_basic: bool,
    ) -> Self {
        Self {
            rtsp,
            target,
            credentials,
            budget,
            allow_basic,
            cached: RefCell::new(None),
        }
    }

    fn url(&self, port: u16, path: &str) -> String {
        uri::build(self.target.ip, port, path, false)
    }

    fn header(&self, challenge: &Challenge, url: &str) -> Option<String> {
        let (user, password) = self.credentials?;
        Some(digest::authorization(
            challenge,
            user,
            password,
            "DESCRIBE",
            url,
            &digest::cnonce(),
        ))
    }

    fn basic(&self) -> Option<String> {
        let (user, password) = self.credentials?;
        Some(format!(
            "Basic {}",
            STANDARD.encode(format!("{user}:{password}"))
        ))
    }

    fn send(&self, port: u16, url: &str, auth: Option<&str>) -> CamResult<RtspReply> {
        self.rtsp
            .request(self.target.with_port(port), "DESCRIBE", url, auth)
    }

    fn outcome(reply: &RtspReply) -> CamResult<Sdp> {
        if reply.status == 200 {
            sdp::parse(&reply.body).ok_or(CamError::NoStream)
        } else {
            Err(CamError::NoStream)
        }
    }

    pub fn describe(&self, port: u16, path: &str) -> CamResult<Sdp> {
        self.budget.ensure()?;
        let url = self.url(port, path);
        let cached = self.cached.borrow().clone();
        let first_auth = cached.as_ref().and_then(|c| self.header(c, &url));
        let first = self.send(port, &url, first_auth.as_deref())?;
        if first.status != 401 {
            return Self::outcome(&first);
        }
        if first_auth.is_some() {
            *self.cached.borrow_mut() = None;
        }
        let challenges = if first_auth.is_some() {
            self.send(port, &url, None)?.challenges
        } else {
            first.challenges
        };
        self.authenticate(port, &url, &challenges)
    }

    fn authenticate(&self, port: u16, url: &str, challenges: &[String]) -> CamResult<Sdp> {
        let digest = challenges.iter().find_map(|c| digest::parse(c));
        let header = match digest {
            Some(challenge) => {
                let value = self.header(&challenge, url).ok_or(CamError::AuthFailed)?;
                *self.cached.borrow_mut() = Some(challenge);
                value
            }
            None if self.allow_basic
                && challenges
                    .iter()
                    .any(|c| c.to_ascii_lowercase().starts_with("basic")) =>
            {
                self.basic().ok_or(CamError::AuthFailed)?
            }
            None => return Err(CamError::AuthFailed),
        };
        let reply = self.send(port, url, Some(&header))?;
        if reply.status == 401 {
            *self.cached.borrow_mut() = None;
            self.budget.record_failure();
            return Err(CamError::AuthFailed);
        }
        Self::outcome(&reply)
    }
}
