use std::net::IpAddr;
use std::time::Instant;

use nuxiva_cam_net::{AuthBudget, Guard, Target};
use nuxiva_cam_onvif::http::Http;
use nuxiva_cam_profiles::Catalog;
use nuxiva_cam_proto::{
    AccessRequest, CamError, CamResult, Capabilities, DeviceInfo, Discovery, Method, Stage,
    StageEvent, StreamProfile, StreamRole, Warning,
};

use crate::describe::Describer;
use crate::fingerprint::open_ports;
use crate::onvif_flow::{self, Outcome};
use crate::probe;
use crate::rtsp::Rtsp;
use crate::settings::Settings;
use crate::sink::Sink;
use crate::uri;

pub struct Engine<'a, H: Http, R: Rtsp, S: Sink> {
    pub http: &'a H,
    pub rtsp: &'a R,
    pub sink: &'a S,
    pub settings: Settings,
}

impl<H: Http, R: Rtsp, S: Sink> std::fmt::Debug for Engine<'_, H, R, S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

fn channel(request: &AccessRequest) -> u8 {
    request
        .brand_hint
        .rsplit_once("_ch")
        .and_then(|(_, n)| n.parse().ok())
        .unwrap_or(1)
}

fn credentials(request: &AccessRequest) -> Option<(&str, &str)> {
    (!request.user.is_empty()).then_some((request.user.as_str(), request.password.as_str()))
}

impl<H: Http, R: Rtsp, S: Sink> Engine<'_, H, R, S> {
    fn stage(&self, stage: Stage, percent: u8) {
        self.sink.emit(&StageEvent::new(stage, percent));
    }

    pub fn run(&self, request: &AccessRequest, guard: &Guard) -> CamResult<Discovery> {
        request.validate()?;
        let started = Instant::now();
        let deadline = started
            .checked_add(self.settings.deadline)
            .unwrap_or(started);
        self.stage(Stage::Guard, 5);
        let target = guard.resolve(&request.host, request.port)?;
        self.stage(Stage::Fingerprint, 15);
        let (http_open, rtsp_open) = self.fingerprint(request, target.ip);
        if http_open.is_empty() && rtsp_open.is_empty() {
            return Err(CamError::NetUnreachable);
        }
        let budget = AuthBudget::new(self.settings.auth_attempts);
        self.stage(Stage::Onvif, 35);
        let mut discovery = match self.try_onvif(guard, target, request, &budget, &http_open)? {
            Some(outcome) => Self::from_onvif(request, outcome),
            None => self.probe_streams(request, target, &budget, &rtsp_open, deadline)?,
        };
        self.stage(Stage::Verify, 95);
        self.verify(request, target, &budget, &mut discovery);
        if discovery.streams.is_empty() {
            return Err(CamError::NoStream);
        }
        discovery.advice = nuxiva_cam_proto::advise(&discovery.streams);
        self.stage(Stage::Done, 100);
        Ok(discovery)
    }

    fn fingerprint(&self, request: &AccessRequest, ip: IpAddr) -> (Vec<u16>, Vec<u16>) {
        let http = if request.port == 0 {
            self.settings.http_ports.clone()
        } else {
            vec![request.port]
        };
        let mut all = http.clone();
        all.extend(
            self.settings
                .rtsp_ports
                .iter()
                .copied()
                .filter(|p| !http.contains(p)),
        );
        let open = open_ports(ip, &all, self.settings.connect_timeout);
        let http_open = open.iter().copied().filter(|p| http.contains(p)).collect();
        let rtsp_open = open
            .iter()
            .copied()
            .filter(|p| self.settings.rtsp_ports.contains(p))
            .collect();
        (http_open, rtsp_open)
    }

    fn try_onvif(
        &self,
        guard: &Guard,
        target: Target,
        request: &AccessRequest,
        budget: &AuthBudget,
        http_open: &[u16],
    ) -> CamResult<Option<Outcome>> {
        for port in http_open {
            let candidate = target.with_port(*port);
            let Ok(skew) = onvif_flow::presence(self.http, candidate) else {
                continue;
            };
            self.stage(Stage::Profiles, 55);
            return match onvif_flow::collect(self.http, guard, candidate, request, budget, skew) {
                Ok(outcome) => Ok(Some(outcome)),
                Err(error @ (CamError::AuthFailed | CamError::AuthLocked)) => Err(error),
                Err(_) => Ok(None),
            };
        }
        Ok(None)
    }

    fn from_onvif(request: &AccessRequest, outcome: Outcome) -> Discovery {
        Discovery {
            host: request.host.clone(),
            method: Method::Onvif,
            brand: outcome.device.vendor.to_ascii_lowercase(),
            device: outcome.device,
            streams: outcome.streams,
            capabilities: outcome.capabilities,
            clock_skew_s: outcome.skew,
            warnings: outcome.warnings,
            advice: Vec::new(),
        }
    }

    fn probe_streams(
        &self,
        request: &AccessRequest,
        target: Target,
        budget: &AuthBudget,
        rtsp_open: &[u16],
        deadline: Instant,
    ) -> CamResult<Discovery> {
        self.stage(Stage::PathProbe, 70);
        if rtsp_open.is_empty() {
            return Err(CamError::NoStream);
        }
        let catalog = Catalog::load()?;
        let banner = self.banner(target, rtsp_open);
        let candidates = catalog.candidates(
            &[request.brand_hint.as_str(), banner.as_str()],
            channel(request),
            rtsp_open,
            self.settings.max_candidates,
        );
        let describer = Describer::new(
            self.rtsp,
            target,
            credentials(request),
            budget,
            request.allow_basic_plain,
        );
        let hits = probe::run(
            &describer,
            target,
            &candidates,
            self.settings.max_hits,
            deadline,
            budget,
        )?;
        self.stage(Stage::SubStream, 85);
        let mut warnings = vec![Warning::new("cam.warning.onvif_absent")];
        if request.allow_basic_plain {
            warnings.push(Warning::new("cam.warning.basic_plain_allowed"));
        }
        let brand = hits.first().map_or_else(String::new, |h| {
            h.stream.name.split(' ').next().unwrap_or("").to_owned()
        });
        Ok(Discovery {
            host: request.host.clone(),
            method: Method::RtspProbe,
            device: DeviceInfo::default(),
            brand,
            streams: hits.into_iter().map(|h| h.stream).collect(),
            capabilities: Capabilities::default(),
            clock_skew_s: 0,
            warnings,
            advice: Vec::new(),
        })
    }

    fn banner(&self, target: Target, rtsp_open: &[u16]) -> String {
        let port = rtsp_open.first().copied().unwrap_or(554);
        let url = uri::build(target.ip, port, "/", false);
        self.rtsp
            .request(target.with_port(port), "OPTIONS", &url, None)
            .map(|reply| reply.server)
            .unwrap_or_default()
    }

    fn verify(
        &self,
        request: &AccessRequest,
        target: Target,
        budget: &AuthBudget,
        discovery: &mut Discovery,
    ) {
        let describer = Describer::new(
            self.rtsp,
            target,
            credentials(request),
            budget,
            request.allow_basic_plain,
        );
        let mut warnings = Vec::new();
        for stream in discovery
            .streams
            .iter_mut()
            .filter(|s| !s.verified && s.role != StreamRole::Snapshot)
        {
            Self::verify_one(&describer, stream, &mut warnings);
        }
        discovery.warnings.extend(warnings);
    }

    fn verify_one(
        describer: &Describer<'_, R>,
        stream: &mut StreamProfile,
        warnings: &mut Vec<Warning>,
    ) {
        let Ok(parsed) = uri::parse(&stream.uri, 554) else {
            return;
        };
        match describer.describe(parsed.port, &parsed.path) {
            Ok(sdp) => {
                stream.verified = true;
                stream.audio |= sdp.audio;
                if stream.width == 0 {
                    stream.width = sdp.width;
                    stream.height = sdp.height;
                }
            }
            Err(CamError::AuthFailed | CamError::AuthLocked) => {
                warnings.push(Warning::new("cam.warning.rtsp_auth_failed"));
            }
            Err(_) => warnings.push(Warning::new("cam.warning.stream_unverified")),
        }
    }
}
