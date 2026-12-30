use solar_console::{ApiExtension, ApiReply, Request};

#[derive(Debug, Default)]
pub struct Chain {
    parts: Vec<Box<dyn ApiExtension>>,
}

impl Chain {
    #[must_use]
    pub fn new(parts: Vec<Box<dyn ApiExtension>>) -> Self {
        Self { parts }
    }
}

impl ApiExtension for Chain {
    fn handle(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        peer: &str,
        now_ms: u64,
    ) -> Option<ApiReply> {
        self.parts
            .iter_mut()
            .find_map(|part| part.handle(request, session_user, peer, now_ms))
    }
}
