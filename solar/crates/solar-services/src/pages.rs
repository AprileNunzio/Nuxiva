use crate::form::escape;
use crate::i18n::{Locale, text};

pub const STYLE: &str = "body{font-family:system-ui,sans-serif;background:#0b1020;color:#e8ecf8;margin:0;display:grid;place-items:center;min-height:100vh}main{width:min(92vw,26rem);padding:1.5rem;background:#141b33;border-radius:12px}label{display:block;margin:.8rem 0 .3rem}input{width:100%;box-sizing:border-box;padding:.7rem;border-radius:8px;border:1px solid #3a4572;background:#0b1020;color:inherit;font-size:1rem}button{margin-top:1rem;width:100%;padding:.8rem;border:0;border-radius:8px;background:#6c8cff;color:#fff;font-size:1rem}p.error{color:#ff808c}";

fn shell(locale: Locale, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title><link rel=\"stylesheet\" href=\"/solar.css\"></head><body><main>{body}</main></body></html>",
        lang = text(locale, "solar.web.language"),
        title = text(locale, "solar.web.title"),
    )
}

#[must_use]
pub fn login(locale: Locale, error: Option<&str>) -> String {
    let message = error.map_or_else(String::new, |key| {
        format!(
            "<p class=\"error\" role=\"alert\">{}</p>",
            escape(text(locale, key))
        )
    });
    shell(
        locale,
        &format!(
            "<h1>{title}</h1><h2>{login}</h2>{message}<form method=\"post\" action=\"/login\" autocomplete=\"off\"><label for=\"user\">{user}</label><input id=\"user\" name=\"user\" required maxlength=\"64\" autocomplete=\"username\"><label for=\"password\">{password}</label><input id=\"password\" name=\"password\" type=\"password\" required maxlength=\"256\" autocomplete=\"current-password\"><button type=\"submit\">{submit}</button></form>",
            title = text(locale, "solar.web.title"),
            login = text(locale, "solar.web.login"),
            user = text(locale, "solar.web.user"),
            password = text(locale, "solar.web.password"),
            submit = text(locale, "solar.web.submit"),
        ),
    )
}

#[must_use]
pub fn dashboard(locale: Locale, user: &str, csrf: &str) -> String {
    shell(
        locale,
        &format!(
            "<h1>{welcome}</h1><p>{user}</p><p>{session}</p><form method=\"post\" action=\"/logout\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><button type=\"submit\">{logout}</button></form>",
            welcome = text(locale, "solar.web.welcome"),
            user = escape(user),
            session = text(locale, "solar.web.session"),
            csrf = escape(csrf),
            logout = text(locale, "solar.web.logout"),
        ),
    )
}
