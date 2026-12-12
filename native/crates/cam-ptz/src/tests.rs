use std::cell::RefCell;

use nuxiva_cam_net::{Guard, Target};
use nuxiva_cam_onvif::http::{Http, HttpRequest, HttpResponse};
use nuxiva_cam_proto::{AccessRequest, CamError, CamResult};

use crate::{Command, execute, presets, soap};

struct Fake {
    seen: RefCell<Vec<String>>,
}

const CAPS: &str = "<Capabilities><Media><XAddr>http://10.0.0.5/onvif/media_service</XAddr></Media><PTZ><XAddr>http://10.0.0.5/onvif/ptz_service</XAddr></PTZ></Capabilities>";
const PROFILES: &str = "<GetProfilesResponse><Profiles token=\"p1\"><Name>main</Name></Profiles><Profiles token=\"p2\"><Name>ptz</Name><PTZConfiguration token=\"c\"/></Profiles></GetProfilesResponse>";
const PRESETS: &str = "<GetPresetsResponse><Preset token=\"1\"><Name>Porta</Name></Preset><Preset token=\"2\"><Name>Garage</Name></Preset></GetPresetsResponse>";

impl Http for Fake {
    fn post(&self, _: Target, request: &HttpRequest<'_>) -> CamResult<HttpResponse> {
        self.seen.borrow_mut().push(request.body.to_owned());
        let body = if request.body.contains("GetCapabilities") {
            CAPS
        } else if request.body.contains("GetProfiles") {
            PROFILES
        } else if request.body.contains("GetPresets") {
            PRESETS
        } else {
            "<ok/>"
        };
        Ok(HttpResponse {
            status: 200,
            challenges: vec![],
            body: body.to_owned(),
        })
    }
}

fn access() -> AccessRequest {
    AccessRequest {
        host: "10.0.0.5".into(),
        port: 0,
        user: String::new(),
        password: String::new(),
        networks: vec!["10.0.0.0/8".into()],
        own_addrs: vec![],
        allow_basic_plain: false,
        brand_hint: String::new(),
    }
}

fn guard() -> Guard {
    Guard::from_request(&access()).unwrap_or_else(|e| unreachable!("{e}"))
}

#[test]
fn builders_escape_input() {
    let body = soap::goto_preset("p\"<1", "x</PresetToken><evil/>");
    assert!(!body.contains("<evil/>"));
    assert!(soap::continuous_move("p", 0.5, -0.5, 0.0).contains("x=\"0.500\" y=\"-0.500\""));
}

#[test]
fn command_validation() {
    assert!(
        Command::Move {
            pan: 2.0,
            tilt: 0.0,
            zoom: 0.0
        }
        .validate()
        .is_err()
    );
    assert!(
        Command::Move {
            pan: f32::NAN,
            tilt: 0.0,
            zoom: 0.0
        }
        .validate()
        .is_err()
    );
    assert!(
        Command::Goto {
            preset: "a b".into()
        }
        .validate()
        .is_err()
    );
    assert!(
        Command::SetPreset {
            name: String::new()
        }
        .validate()
        .is_err()
    );
    assert!(Command::Stop.validate().is_ok());
}

#[test]
fn presets_parse() {
    let list = presets::parse(PRESETS).unwrap_or_default();
    assert_eq!(list.len(), 2);
    assert_eq!(list.first().map(|p| p.name.as_str()), Some("Porta"));
}

#[test]
fn execute_picks_ptz_profile_and_sends_move() {
    let http = Fake {
        seen: RefCell::new(vec![]),
    };
    let out = execute(
        &http,
        &guard(),
        &access(),
        "",
        &Command::Move {
            pan: 1.0,
            tilt: 0.0,
            zoom: 0.0,
        },
    );
    assert!(out.is_ok_and(|o| o.ok));
    let seen = http.seen.borrow();
    assert!(seen.last().is_some_and(
        |b| b.contains("ContinuousMove") && b.contains("<ProfileToken>p2</ProfileToken>")
    ));
}

#[test]
fn execute_lists_presets_and_rejects_public_hosts() {
    let http = Fake {
        seen: RefCell::new(vec![]),
    };
    let out = execute(&http, &guard(), &access(), "p2", &Command::Presets).unwrap_or_default();
    assert_eq!(out.presets.len(), 2);
    let mut public = access();
    public.host = "8.8.8.8".into();
    let res = execute(&http, &guard(), &public, "p2", &Command::Stop);
    assert!(matches!(res, Err(CamError::NetDenied)));
}
