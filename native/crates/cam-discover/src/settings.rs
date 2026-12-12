use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Settings {
    pub http_ports: Vec<u16>,
    pub rtsp_ports: Vec<u16>,
    pub connect_timeout: Duration,
    pub deadline: Duration,
    pub max_candidates: usize,
    pub max_hits: usize,
    pub auth_attempts: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            http_ports: vec![80, 8000, 8080, 8899, 2020, 5000, 8081],
            rtsp_ports: vec![554, 8554, 7447, 88],
            connect_timeout: Duration::from_millis(500),
            deadline: Duration::from_secs(40),
            max_candidates: 48,
            max_hits: 4,
            auth_attempts: 3,
        }
    }
}
