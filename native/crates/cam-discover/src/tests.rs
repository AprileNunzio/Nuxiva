use std::cell::RefCell;

use nuxiva_cam_net::Guard;
use nuxiva_cam_onvif::StdHttp;
use nuxiva_cam_proto::{
    AccessRequest, CamError, Capability, Codec, Method, Stage, StageEvent, StreamRole,
};
use nuxiva_cam_sim::{AuthMode, Sim, SimConfig, SimProfile};

use crate::engine::Engine;
use crate::rtsp::StdRtsp;
use crate::sdp;
use crate::settings::Settings;
use crate::sink::Sink;
use crate::uri;

#[derive(Default)]
struct Collect(RefCell<Vec<StageEvent>>);

impl Sink for Collect {
    fn emit(&self, event: &StageEvent) {
        self.0.borrow_mut().push(event.clone());
    }
}

fn request(password: &str) -> AccessRequest {
    AccessRequest {
        host: "127.0.0.1".to_owned(),
        port: 0,
        user: "admin".to_owned(),
        password: password.to_owned(),
        networks: Vec::new(),
        own_addrs: Vec::new(),
        allow_basic_plain: false,
        brand_hint: String::new(),
    }
}

fn settings(sim: &Sim) -> Settings {
    Settings {
        http_ports: vec![sim.http_port],
        rtsp_ports: vec![sim.rtsp_port],
        deadline: std::time::Duration::from_secs(10),
        ..Settings::default()
    }
}

fn discover(
    sim: &Sim,
    password: &str,
) -> (
    Result<nuxiva_cam_proto::Discovery, CamError>,
    Vec<StageEvent>,
) {
    let (http, rtsp, sink) = (StdHttp::default(), StdRtsp::default(), Collect::default());
    let engine = Engine {
        http: &http,
        rtsp: &rtsp,
        sink: &sink,
        settings: settings(sim),
    };
    let result = engine.run(&request(password), &Guard::loopback_tests());
    (result, sink.0.into_inner())
}

fn probe_sim(rtsp_auth: bool) -> Sim {
    let config = SimConfig {
        onvif: false,
        rtsp_auth,
        vendor: String::new(),
        rtsp_banner: "Hikvision Rtsp Server".to_owned(),
        rtsp_paths: vec![
            "/Streaming/Channels/101".to_owned(),
            "/Streaming/Channels/102".to_owned(),
        ],
        profiles: vec![SimProfile::new("x", "/x", 1, 1)],
        ..SimConfig::default()
    };
    Sim::start(config).unwrap_or_else(|_| unreachable!())
}

#[test]
fn onvif_discovery_finds_verified_streams() {
    let sim = Sim::start(SimConfig::default()).unwrap_or_else(|_| unreachable!());
    let (result, events) = discover(&sim, "s3cret");
    let found = result.unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(found.method, Method::Onvif);
    assert_eq!(found.device.vendor, "Acme");
    assert_eq!(found.streams.len(), 2);
    let main = found.streams.first().unwrap_or_else(|| unreachable!());
    assert_eq!(
        (main.role, main.width, main.codec),
        (StreamRole::Main, 2560, Codec::H264)
    );
    assert!(found.streams.iter().all(|s| s.verified));
    assert!(
        found
            .streams
            .iter()
            .all(|s| !s.uri.contains('@') && !s.uri.contains("s3cret"))
    );
    assert!(found.capabilities.has(Capability::AudioIn));
    assert!(
        events
            .iter()
            .any(|e| e.stage == Stage::Done && e.percent == 100)
    );
    let order: Vec<u8> = events.iter().map(|e| e.percent).collect();
    assert!(order.is_sorted());
}

#[test]
fn path_probe_takes_over_when_onvif_is_absent() {
    let sim = probe_sim(true);
    let (result, _) = discover(&sim, "s3cret");
    let found = result.unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(found.method, Method::RtspProbe);
    assert_eq!(found.brand, "hikvision");
    let roles: Vec<_> = found.streams.iter().map(|s| s.role).collect();
    assert_eq!(roles, vec![StreamRole::Main, StreamRole::Sub]);
    assert!(found.streams.iter().all(|s| s.verified && s.audio));
    assert!(
        found
            .streams
            .iter()
            .any(|s| s.uri.ends_with("/Streaming/Channels/102"))
    );
    assert!(
        found
            .warnings
            .iter()
            .any(|w| w.code == "cam.warning.onvif_absent")
    );
}

#[test]
fn open_streams_need_no_credentials() {
    let sim = probe_sim(false);
    let (http, rtsp, sink) = (StdHttp::default(), StdRtsp::default(), Collect::default());
    let engine = Engine {
        http: &http,
        rtsp: &rtsp,
        sink: &sink,
        settings: settings(&sim),
    };
    let mut anonymous = request("");
    anonymous.user = String::new();
    let found = engine
        .run(&anonymous, &Guard::loopback_tests())
        .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(found.streams.len(), 2);
}

#[test]
fn wrong_password_on_onvif_stops_quickly() {
    let sim = Sim::start(SimConfig {
        auth: AuthMode::Either,
        ..SimConfig::default()
    })
    .unwrap_or_else(|_| unreachable!());
    let (result, _) = discover(&sim, "wrong");
    assert_eq!(result.map(|_| ()), Err(CamError::AuthFailed));
    assert!(sim.rejections() <= 4, "{}", sim.rejections());
}

#[test]
fn wrong_password_on_rtsp_stops_after_one_rejection() {
    let sim = probe_sim(true);
    let (result, _) = discover(&sim, "wrong");
    assert_eq!(result.map(|_| ()), Err(CamError::AuthFailed));
    assert!(sim.rejections() <= 5, "{}", sim.rejections());
}

#[test]
fn production_guard_refuses_loopback_and_public_hosts() {
    let sim = Sim::start(SimConfig::default()).unwrap_or_else(|_| unreachable!());
    let (http, rtsp, sink) = (StdHttp::default(), StdRtsp::default(), Collect::default());
    let engine = Engine {
        http: &http,
        rtsp: &rtsp,
        sink: &sink,
        settings: settings(&sim),
    };
    let req = request("s3cret");
    let guard = Guard::from_request(&req).unwrap_or_else(|_| unreachable!());
    assert_eq!(
        engine.run(&req, &guard).map(|_| ()),
        Err(CamError::NetDenied)
    );
    let mut public = request("x");
    public.host = "8.8.8.8".to_owned();
    assert_eq!(
        engine.run(&public, &guard).map(|_| ()),
        Err(CamError::NetDenied)
    );
    let mut hostile = request("x");
    hostile.host = "a;b".to_owned();
    assert_eq!(
        engine.run(&hostile, &guard).map(|_| ()),
        Err(CamError::InvalidInput)
    );
}

#[test]
fn closed_host_is_reported_as_unreachable() {
    let sim = Sim::start(SimConfig::default()).unwrap_or_else(|_| unreachable!());
    let mut closed = settings(&sim);
    closed.http_ports = vec![1];
    closed.rtsp_ports = vec![2];
    let (http, rtsp, sink) = (StdHttp::default(), StdRtsp::default(), Collect::default());
    let engine = Engine {
        http: &http,
        rtsp: &rtsp,
        sink: &sink,
        settings: closed,
    };
    let result = engine.run(&request("s3cret"), &Guard::loopback_tests());
    assert_eq!(result.map(|_| ()), Err(CamError::NetUnreachable));
}

#[test]
fn sdp_and_uri_parsing() {
    let text = "v=0\r\nm=video 0 RTP/AVP 96\r\na=rtpmap:96 H265/90000\r\na=x-dimensions:1920,1080\r\nm=audio 0 RTP/AVP 8\r\n";
    let parsed = sdp::parse(text).unwrap_or_default();
    assert_eq!(
        (parsed.codec, parsed.width, parsed.height, parsed.audio),
        (Some(Codec::H265), 1920, 1080, true)
    );
    assert!(sdp::parse("v=0\r\nm=audio 0 RTP/AVP 8\r\n").is_none());
    let u =
        uri::parse("rtsp://user:pw@10.0.0.7:8554/a/b?x=1", 554).unwrap_or_else(|_| unreachable!());
    assert_eq!(
        (u.host.as_str(), u.port, u.path.as_str()),
        ("10.0.0.7", 8554, "/a/b?x=1")
    );
    assert!(uri::parse("file:///etc/passwd", 554).is_err());
    assert!(uri::parse("http://", 80).is_err());
}

#[test]
fn apply_changes_only_requested_encoder_fields() {
    use crate::apply::{ApplyRequest, run};
    let sim = Sim::start(SimConfig::default()).unwrap_or_else(|_| unreachable!());
    let (_, _) = discover(&sim, "s3cret");
    let token = SimConfig::default()
        .profiles
        .first()
        .map(|p| p.token.clone())
        .unwrap_or_default();
    let request = ApplyRequest {
        access: self::request("s3cret"),
        profile: token.clone(),
        fps: Some(15),
        bitrate_kbps: Some(1024),
    };
    let done = run(
        &StdHttp::default(),
        &Guard::loopback_tests(),
        &settings(&sim),
        &request,
    )
    .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!((done.fps, done.bitrate_kbps), (15, 1024));
    let sent = sim.applied();
    assert_eq!(sent.len(), 1);
    assert!(
        sent.iter()
            .all(|b| b.contains("<tt:FrameRateLimit>15<") && b.contains("<tt:BitrateLimit>1024<"))
    );
    let bad = ApplyRequest {
        profile: "../x".to_owned(),
        ..request
    };
    assert!(
        run(
            &StdHttp::default(),
            &Guard::loopback_tests(),
            &settings(&sim),
            &bad
        )
        .is_err()
    );
}
