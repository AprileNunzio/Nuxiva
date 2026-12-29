use solar_console::{Asset, AssetSource};

const HTML: &str = "text/html; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JSON: &str = "application/json; charset=utf-8";

#[derive(Debug)]
pub struct WebAssets;

impl AssetSource for WebAssets {
    fn asset(&self, path: &str) -> Option<Asset> {
        let (content_type, body) = match path {
            "/" | "/widgets" | "/index.html" => {
                (HTML, include_str!("../../../web/widgets/index.html"))
            }
            "/app.js" => (JS, include_str!("../../../web/widgets/app.js")),
            "/webauthn.js" => (JS, include_str!("../../../web/widgets/webauthn.js")),
            "/panel.js" => (JS, include_str!("../../../web/widgets/panel.js")),
            "/security.js" => (JS, include_str!("../../../web/widgets/security.js")),
            "/render.js" => (JS, include_str!("../../../web/widgets/render.js")),
            "/style.css" => (CSS, include_str!("../../../web/widgets/style.css")),
            "/i18n/it.json" => (JSON, include_str!("../../../web/widgets/i18n/it.json")),
            "/i18n/en.json" => (JSON, include_str!("../../../web/widgets/i18n/en.json")),
            "/i18n/fr.json" => (JSON, include_str!("../../../web/widgets/i18n/fr.json")),
            "/i18n/es.json" => (JSON, include_str!("../../../web/widgets/i18n/es.json")),
            _ => return None,
        };
        Some(Asset { content_type, body })
    }
}
