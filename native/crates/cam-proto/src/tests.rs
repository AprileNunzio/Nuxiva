use crate::codec::Codec;
use crate::request::AccessRequest;
use crate::stream::{StreamProfile, StreamRole, assign_roles};

fn profile(token: &str, width: u32, height: u32, kbps: u32) -> StreamProfile {
    StreamProfile {
        token: token.to_owned(),
        name: token.to_owned(),
        role: StreamRole::Third,
        uri: format!("rtsp://10.0.0.2/{token}"),
        codec: Codec::H264,
        width,
        height,
        fps: 25,
        bitrate_kbps: kbps,
        audio: false,
        verified: false,
    }
}

fn request(host: &str) -> AccessRequest {
    AccessRequest {
        host: host.to_owned(),
        port: 0,
        user: "admin".to_owned(),
        password: "secret".to_owned(),
        networks: Vec::new(),
        own_addrs: Vec::new(),
        allow_basic_plain: false,
        brand_hint: String::new(),
    }
}

#[test]
fn codec_names_are_normalised() {
    assert_eq!(Codec::parse("H.264"), Codec::H264);
    assert_eq!(Codec::parse("HEVC"), Codec::H265);
    assert_eq!(Codec::parse("JPEG"), Codec::Mjpeg);
    assert_eq!(Codec::parse("vp9"), Codec::Unknown);
    assert!(Codec::H265.passthrough());
    assert!(!Codec::Mjpeg.passthrough());
}

#[test]
fn roles_follow_resolution() {
    let mut streams = vec![
        profile("c", 640, 360, 512),
        profile("a", 2560, 1440, 4096),
        profile("b", 1280, 720, 1024),
        profile("d", 320, 240, 128),
    ];
    assign_roles(&mut streams);
    let roles: Vec<_> = streams.iter().map(|s| (s.token.as_str(), s.role)).collect();
    assert_eq!(
        roles,
        vec![
            ("a", StreamRole::Main),
            ("b", StreamRole::Sub),
            ("c", StreamRole::Third),
            ("d", StreamRole::Third),
        ]
    );
}

#[test]
fn request_validation_rejects_hostile_values() {
    assert!(request("192.168.1.20").validate().is_ok());
    assert!(request("cam-1.local").validate().is_ok());
    assert!(request("").validate().is_err());
    assert!(request("cam;rm -rf").validate().is_err());
    assert!(request("a b").validate().is_err());
    let mut long = request("10.0.0.1");
    long.password = "x".repeat(200);
    assert!(long.validate().is_err());
    let mut control = request("10.0.0.1");
    control.user = "ad\nmin".to_owned();
    assert!(control.validate().is_err());
}

#[test]
fn debug_never_prints_password() {
    let text = format!("{:?}", request("10.0.0.1"));
    assert!(!text.contains("secret"));
}

fn stream(
    role: crate::StreamRole,
    token: &str,
    w: u32,
    h: u32,
    fps: u32,
    kbps: u32,
) -> crate::StreamProfile {
    crate::StreamProfile {
        token: token.into(),
        name: token.into(),
        role,
        uri: String::new(),
        codec: crate::Codec::H264,
        width: w,
        height: h,
        fps,
        bitrate_kbps: kbps,
        audio: false,
        verified: true,
    }
}

#[test]
fn advice_flags_heavy_streams() {
    use crate::{StreamRole, Topic, advise};
    let streams = [
        stream(StreamRole::Main, "m", 2560, 1440, 30, 16384),
        stream(StreamRole::Sub, "s", 1280, 720, 25, 2048),
    ];
    let topics: Vec<Topic> = advise(&streams).iter().map(|a| a.topic).collect();
    assert!(
        topics.contains(&Topic::Bitrate)
            && topics.contains(&Topic::Fps)
            && topics.contains(&Topic::Resolution)
    );
    let fine = [
        stream(StreamRole::Main, "m", 1920, 1080, 20, 2048),
        stream(StreamRole::Sub, "s", 640, 360, 10, 512),
    ];
    assert!(advise(&fine).is_empty());
    let only_main = [stream(StreamRole::Main, "m", 3840, 2160, 20, 4096)];
    assert!(
        advise(&only_main)
            .iter()
            .any(|a| a.topic == Topic::SubMissing)
    );
}
