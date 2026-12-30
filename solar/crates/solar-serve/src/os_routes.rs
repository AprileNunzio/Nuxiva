use solar_console::{ApiReply, Request};
use solar_osapi::Identity;

use crate::auth_ext::{AuthExt, reply};

fn unauthorized() -> ApiReply {
    reply(
        401,
        r#"{"error":"solar.error.console.unauthorized"}"#.to_owned(),
    )
}

impl AuthExt {
    pub fn os_route(
        &mut self,
        request: &Request,
        session_user: Option<&str>,
        now_ms: u64,
    ) -> Option<ApiReply> {
        self.os.as_ref()?;
        if let Some(open) = solar_osapi::OsApi::public(request) {
            return Some(open);
        }
        let Some(me) = session_user else {
            return Some(unauthorized());
        };
        let Some(user) = self.accounts.get(me) else {
            return Some(unauthorized());
        };
        let who = Identity {
            id: user.id.clone(),
            name: user.name.clone(),
            admin: self.accounts.is_admin(me),
            groups: Vec::new(),
            capabilities: user.permissions.clone(),
        };
        self.os.as_mut()?.respond(&who, request, now_ms)
    }
}
