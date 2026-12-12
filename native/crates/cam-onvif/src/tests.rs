use std::net::{IpAddr, Ipv4Addr};

use nuxiva_cam_net::{AuthBudget, Target};
use nuxiva_cam_proto::CamError;
use nuxiva_cam_sim::{AuthMode, Sim, SimConfig};

use crate::client::{Credentials, OnvifClient};
use crate::http::StdHttp;
use crate::soap;
use crate::time::{from_parts, iso, parse_iso};
use crate::wsse;
use crate::xml;
use crate::{digest, parse};

fn target(port: u16) -> Target {
    Target {
        ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        port,
    }
}

fn creds(password: &str) -> Credentials {
    Credentials {
        user: "admin".to_owned(),
        password: password.to_owned(),
    }
}

fn sim(auth: AuthMode) -> Sim {
    let config = SimConfig {
        auth,
        ..SimConfig::default()
    };
    Sim::start(config).unwrap_or_else(|_| unreachable!())
}

#[test]
fn time_round_trips() {
    assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso(1_700_000_000), "2023-11-14T22:13:20Z");
    assert_eq!(parse_iso("2023-11-14T22:13:20Z"), Some(1_700_000_000));
    assert_eq!(
        from_parts(2024, 2, 29, 12, 0, 0),
        parse_iso("2024-02-29T12:00:00Z")
    );
    assert_eq!(from_parts(1969, 1, 1, 0, 0, 0), None);
    assert_eq!(parse_iso("garbage"), None);
}

#[test]
fn wsse_digest_matches_the_specification_vector() {
    let nonce = base64_nonce("LKqI6G/AikKCQrN0zqZFlg==");
    let value = wsse::digest(&nonce, "2010-09-16T07:50:45Z", "userpassword");
    assert_eq!(value, "tuOSpGlFlIXsozq4HFNeeGeFLEI=");
}

fn base64_nonce(text: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .unwrap_or_default()
}

#[test]
fn http_digest_matches_the_rfc_vector() {
    let challenge = digest::parse(
        "Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"",
    )
    .unwrap_or_else(|| unreachable!());
    let header = digest::authorization(
        &challenge,
        "Mufasa",
        "Circle Of Life",
        "GET",
        "/dir/index.html",
        "0a4f113b",
    );
    assert!(
        header.contains("response=\"6629fae49393a05397450978507c4ef1\""),
        "{header}"
    );
    assert!(digest::parse("Digest realm=\"x\", nonce=\"y\", algorithm=SHA-512").is_none());
}

#[test]
fn xml_scanner_is_namespace_blind_and_safe() {
    let doc = "<a:Root><b:Item token=\"x1\"><b:Name>A &amp; B</b:Name></b:Item><b:Item token='x2'/></a:Root>";
    let items = xml::find_all(doc, "Item");
    assert_eq!(items.len(), 2);
    assert_eq!(
        xml::attr(items.first().map_or("", |i| i.attrs), "token").as_deref(),
        Some("x1")
    );
    assert_eq!(xml::text(doc, "Name").as_deref(), Some("A & B"));
    assert!(xml::guard("<!DOCTYPE x [<!ENTITY e SYSTEM \"file:///etc/passwd\">]><x/>").is_err());
    assert!(xml::guard(doc).is_ok());
}

#[test]
fn full_exchange_with_either_auth() {
    let sim = sim(AuthMode::Either);
    let http = StdHttp::default();
    let budget = AuthBudget::new(3);
    let client = OnvifClient::new(&http, target(sim.http_port), Some(creds("s3cret")), &budget);
    let anonymous = client.anonymous("/onvif/device_service", &soap::system_date_time());
    assert!(anonymous.is_ok());
    let info = client.call("/onvif/device_service", &soap::device_information());
    let info = info
        .map_err(|e| e.code())
        .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(
        parse::device_info(&info.body).map(|d| d.vendor),
        Ok("Acme".to_owned())
    );
    let profiles = client
        .call("/onvif/media_service", &soap::profiles())
        .map_err(|e| e.code())
        .unwrap_or_else(|e| unreachable!("{e}"));
    let list = parse::profiles(&profiles.body).unwrap_or_default();
    assert_eq!(list.len(), 2);
    assert_eq!(
        list.first().map(|p| (p.width, p.height, p.fps)),
        Some((2560, 1440, 25))
    );
    assert!(list.first().is_some_and(|p| p.audio));
    let uri = client
        .call("/onvif/media_service", &soap::stream_uri("main"))
        .map_err(|e| e.code())
        .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(
        parse::uri(&uri.body).as_deref(),
        Ok(&*format!("rtsp://127.0.0.1:{}/live/main", sim.rtsp_port))
    );
}

#[test]
fn digest_only_cameras_are_supported() {
    let sim = sim(AuthMode::Digest);
    let http = StdHttp::default();
    let budget = AuthBudget::new(3);
    let client = OnvifClient::new(&http, target(sim.http_port), Some(creds("s3cret")), &budget);
    assert!(
        client
            .call("/onvif/device_service", &soap::device_information())
            .is_ok()
    );
    assert!(
        client
            .call("/onvif/media_service", &soap::profiles())
            .is_ok()
    );
    assert_eq!(budget.remaining(), 3);
}

#[test]
fn wsse_only_cameras_are_supported() {
    let sim = sim(AuthMode::Wsse);
    let http = StdHttp::default();
    let budget = AuthBudget::new(3);
    let client = OnvifClient::new(&http, target(sim.http_port), Some(creds("s3cret")), &budget);
    assert!(
        client
            .call("/onvif/device_service", &soap::device_information())
            .is_ok()
    );
}

#[test]
fn wrong_password_stops_after_the_budget() {
    let sim = sim(AuthMode::Either);
    let http = StdHttp::default();
    let budget = AuthBudget::new(2);
    let client = OnvifClient::new(&http, target(sim.http_port), Some(creds("nope")), &budget);
    let path = "/onvif/device_service";
    assert_eq!(
        client.call(path, &soap::device_information()).map(|_| ()),
        Err(CamError::AuthFailed)
    );
    assert_eq!(
        client.call(path, &soap::device_information()).map(|_| ()),
        Err(CamError::AuthFailed)
    );
    let before = sim.rejections();
    assert_eq!(
        client.call(path, &soap::device_information()).map(|_| ()),
        Err(CamError::AuthLocked)
    );
    assert_eq!(sim.rejections(), before);
}

#[test]
fn clock_skew_is_compensated() {
    let config = SimConfig {
        auth: AuthMode::Wsse,
        clock_offset_s: 3 * 3600,
        ..SimConfig::default()
    };
    let sim = Sim::start(config).unwrap_or_else(|_| unreachable!());
    let http = StdHttp::default();
    let budget = AuthBudget::new(3);
    let mut client = OnvifClient::new(&http, target(sim.http_port), Some(creds("s3cret")), &budget);
    let body = client
        .anonymous("/onvif/device_service", &soap::system_date_time())
        .map_err(|e| e.code())
        .unwrap_or_else(|e| unreachable!("{e}"))
        .body;
    let camera = parse::system_time(&body).unwrap_or(0);
    let skew = camera.saturating_sub(crate::time::now());
    assert!((10_790..=10_810).contains(&skew), "{skew}");
    client.set_skew(skew);
    assert!(
        client
            .call("/onvif/device_service", &soap::device_information())
            .is_ok()
    );
}

#[test]
fn hostile_xml_is_rejected() {
    let bomb = "<!DOCTYPE lolz [<!ENTITY lol \"lol\">]><Envelope><Body><Manufacturer>&lol;</Manufacturer></Body></Envelope>";
    assert!(parse::device_info(bomb).is_err());
    assert!(parse::uri("<Uri>rtsp://10.0.0.1/a b</Uri>").is_err());
    assert!(parse::profiles("<Envelope/>").is_err());
}

const ENCODER_RESPONSE: &str = "<trt:GetVideoEncoderConfigurationResponse><trt:Configuration token=\"vt1\">\
<tt:Name>main</tt:Name><tt:UseCount>1</tt:UseCount><tt:Encoding>H264</tt:Encoding>\
<tt:Resolution><tt:Width>1920</tt:Width><tt:Height>1080</tt:Height></tt:Resolution><tt:Quality>5</tt:Quality>\
<tt:RateControl><tt:FrameRateLimit>30</tt:FrameRateLimit><tt:EncodingInterval>1</tt:EncodingInterval><tt:BitrateLimit>8192</tt:BitrateLimit></tt:RateControl>\
<tt:H264><tt:GovLength>60</tt:GovLength><tt:H264Profile>High</tt:H264Profile></tt:H264>\
<tt:Multicast><tt:Address><tt:Type>IPv4</tt:Type><tt:IPv4Address>0.0.0.0</tt:IPv4Address></tt:Address><tt:Port>0</tt:Port><tt:TTL>1</tt:TTL><tt:AutoStart>false</tt:AutoStart></tt:Multicast>\
<tt:SessionTimeout>PT60S</tt:SessionTimeout></trt:Configuration></trt:GetVideoEncoderConfigurationResponse>";

#[test]
fn encoder_roundtrip_changes_only_requested_fields() {
    use crate::encoder::{EncoderChange, parse_config, set_body};
    let config = parse_config(ENCODER_RESPONSE).unwrap_or_default();
    assert_eq!(config.token, "vt1");
    assert_eq!((config.width, config.height, config.fps), (1920, 1080, 30));
    let change = EncoderChange {
        fps: Some(15),
        bitrate_kbps: Some(2048),
    };
    let body = set_body(&config, &change);
    assert!(body.contains("<tt:FrameRateLimit>15</tt:FrameRateLimit>"));
    assert!(body.contains("<tt:BitrateLimit>2048</tt:BitrateLimit>"));
    assert!(body.contains("<tt:Width>1920</tt:Width>"));
    assert!(body.contains("<tt:H264Profile>High</tt:H264Profile>"));
    assert!(body.contains("<ForcePersistence>true</ForcePersistence>"));
}

#[test]
fn encoder_change_rejects_out_of_range_and_doctype() {
    use crate::encoder::{EncoderChange, parse_config};
    assert!(EncoderChange::default().validate().is_err());
    assert!(
        EncoderChange {
            fps: Some(0),
            bitrate_kbps: None
        }
        .validate()
        .is_err()
    );
    assert!(
        EncoderChange {
            fps: None,
            bitrate_kbps: Some(20_000)
        }
        .validate()
        .is_err()
    );
    assert!(parse_config("<!DOCTYPE x><Configuration token=\"a\"/>").is_err());
}
