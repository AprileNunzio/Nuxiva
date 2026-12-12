use serde::Serialize;

use nuxiva_cam_onvif::xml;
use nuxiva_cam_proto::CamResult;

pub const MAX_PRESETS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Preset {
    pub token: String,
    pub name: String,
}

fn clean(raw: &str, limit: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect()
}

pub fn parse(body: &str) -> CamResult<Vec<Preset>> {
    xml::guard(body)?;
    Ok(xml::find_all(body, "Preset")
        .iter()
        .filter_map(|e| {
            let token = xml::attr(e.attrs, "token")?;
            let name = xml::text(e.inner, "Name").unwrap_or_else(|| token.clone());
            Some(Preset {
                token: clean(&token, 64),
                name: clean(&name, 40),
            })
        })
        .take(MAX_PRESETS)
        .collect())
}

#[must_use]
pub fn created_token(body: &str) -> Option<String> {
    xml::text(body, "PresetToken")
        .map(|t| clean(&t, 64))
        .filter(|t| !t.is_empty())
}
