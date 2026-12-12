use std::cell::Cell;

use nuxiva_cam_net::{AuthBudget, Target};
use nuxiva_cam_proto::{CamError, CamResult};

use crate::digest;
use crate::http::{Http, HttpRequest, HttpResponse};
use crate::parse::{is_auth_fault, is_fault};
use crate::soap::envelope;
use crate::wsse;

#[derive(Debug)]
pub struct Credentials {
    pub user: String,
    pub password: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    Wsse,
    Digest,
}

pub struct OnvifClient<'a, H: Http> {
    http: &'a H,
    target: Target,
    credentials: Option<Credentials>,
    budget: &'a AuthBudget,
    skew: i64,
    digest_first: Cell<bool>,
}

impl<'a, H: Http> OnvifClient<'a, H> {
    pub fn new(
        http: &'a H,
        target: Target,
        credentials: Option<Credentials>,
        budget: &'a AuthBudget,
    ) -> Self {
        Self {
            http,
            target,
            credentials,
            budget,
            skew: 0,
            digest_first: Cell::new(false),
        }
    }

    pub fn set_skew(&mut self, skew: i64) {
        self.skew = skew;
    }

    pub fn anonymous(&self, path: &str, body: &str) -> CamResult<HttpResponse> {
        let xml = envelope("", body);
        self.http.post(
            self.target,
            &HttpRequest {
                path,
                body: &xml,
                authorization: None,
            },
        )
    }

    fn rejected(response: &HttpResponse) -> bool {
        response.status == 401 || response.status == 403 || is_auth_fault(&response.body)
    }

    fn accepted(response: &HttpResponse) -> bool {
        response.status == 200 && !is_fault(&response.body)
    }

    fn with_wsse(
        &self,
        path: &str,
        body: &str,
        credentials: &Credentials,
    ) -> CamResult<HttpResponse> {
        let header = wsse::header(&credentials.user, &credentials.password, self.skew)
            .ok_or(CamError::InvalidInput)?;
        let xml = envelope(&header, body);
        self.http.post(
            self.target,
            &HttpRequest {
                path,
                body: &xml,
                authorization: None,
            },
        )
    }

    fn with_digest(
        &self,
        path: &str,
        body: &str,
        credentials: &Credentials,
        challenge: &str,
    ) -> CamResult<HttpResponse> {
        let parsed = digest::parse(challenge).ok_or(CamError::AuthFailed)?;
        let header = digest::authorization(
            &parsed,
            &credentials.user,
            &credentials.password,
            "POST",
            path,
            &digest::cnonce(),
        );
        let xml = envelope("", body);
        self.http.post(
            self.target,
            &HttpRequest {
                path,
                body: &xml,
                authorization: Some(&header),
            },
        )
    }

    pub fn call(&self, path: &str, body: &str) -> CamResult<HttpResponse> {
        let Some(credentials) = &self.credentials else {
            let response = self.anonymous(path, body)?;
            return if Self::accepted(&response) {
                Ok(response)
            } else {
                Err(CamError::AuthFailed)
            };
        };
        self.budget.ensure()?;
        let order = if self.digest_first.get() {
            [Method::Digest, Method::Wsse]
        } else {
            [Method::Wsse, Method::Digest]
        };
        let mut challenge = None;
        for method in order {
            let response = match method {
                Method::Wsse => self.with_wsse(path, body, credentials)?,
                Method::Digest => {
                    let value = match challenge.take() {
                        Some(value) => value,
                        None => self.fetch_challenge(path, body)?,
                    };
                    self.with_digest(path, body, credentials, &value)?
                }
            };
            if Self::accepted(&response) {
                self.digest_first.set(method == Method::Digest);
                return Ok(response);
            }
            if !Self::rejected(&response) {
                return Err(CamError::BadResponse);
            }
            challenge = response
                .challenges
                .iter()
                .find(|c| c.to_ascii_lowercase().starts_with("digest"))
                .cloned();
        }
        self.budget.record_failure();
        Err(CamError::AuthFailed)
    }

    fn fetch_challenge(&self, path: &str, body: &str) -> CamResult<String> {
        let probe = self.anonymous(path, body)?;
        probe
            .challenges
            .iter()
            .find(|c| c.to_ascii_lowercase().starts_with("digest"))
            .cloned()
            .ok_or(CamError::AuthFailed)
    }
}

impl<H: Http> std::fmt::Debug for OnvifClient<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnvifClient")
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}
