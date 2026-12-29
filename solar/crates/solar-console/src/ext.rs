use crate::http::Request;

#[derive(Debug, Clone)]
pub struct ApiReply {
    pub status: u16,
    pub body: String,
    pub grant_session: bool,
    pub subject: Option<String>,
    pub revoke: Option<String>,
}

pub trait ApiExtension: core::fmt::Debug + Send + Sync {
    fn handle(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        peer: &str,
        now_ms: u64,
    ) -> Option<ApiReply>;
}
