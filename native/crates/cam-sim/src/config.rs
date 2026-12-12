#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    Open,
    Wsse,
    Digest,
    Either,
}

#[derive(Debug, Clone)]
pub struct SimProfile {
    pub token: String,
    pub name: String,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u32,
    pub audio: bool,
    pub ptz: bool,
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct SimConfig {
    pub user: String,
    pub password: String,
    pub auth: AuthMode,
    pub rtsp_auth: bool,
    pub vendor: String,
    pub model: String,
    pub onvif: bool,
    pub clock_offset_s: i64,
    pub profiles: Vec<SimProfile>,
    pub rtsp_paths: Vec<String>,
    pub rtsp_banner: String,
}

impl SimProfile {
    #[must_use]
    pub fn new(token: &str, path: &str, width: u32, height: u32) -> Self {
        Self {
            token: token.to_owned(),
            name: token.to_owned(),
            codec: "H264".to_owned(),
            width,
            height,
            fps: 25,
            bitrate: 2048,
            audio: true,
            ptz: false,
            path: path.to_owned(),
        }
    }
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            user: "admin".to_owned(),
            password: "s3cret".to_owned(),
            auth: AuthMode::Either,
            rtsp_auth: true,
            vendor: "Acme".to_owned(),
            model: "C1".to_owned(),
            onvif: true,
            clock_offset_s: 0,
            profiles: vec![
                SimProfile::new("main", "/live/main", 2560, 1440),
                SimProfile::new("sub", "/live/sub", 640, 360),
            ],
            rtsp_paths: vec!["/live/main".to_owned(), "/live/sub".to_owned()],
            rtsp_banner: "Acme RTSP Server".to_owned(),
        }
    }
}
