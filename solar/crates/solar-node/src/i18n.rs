use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};

const IT: &str = include_str!("../i18n/it.json");
const EN: &str = include_str!("../i18n/en.json");
const FR: &str = include_str!("../i18n/fr.json");
const ES: &str = include_str!("../i18n/es.json");

pub const LOCALES: [&str; 4] = ["it", "en", "fr", "es"];

pub fn catalog(locale: &str) -> SolarResult<BTreeMap<String, String>> {
    let raw = match locale {
        "it" => IT,
        "en" => EN,
        "fr" => FR,
        "es" => ES,
        _ => return Err(SolarError::not_found("solar.error.node.locale_unknown")),
    };
    serde_json::from_str(raw).map_err(|_| SolarError::invalid("solar.error.node.catalog_format"))
}

pub fn translate(locale: &str, key: &str) -> SolarResult<String> {
    let table = catalog(locale)?;
    table
        .get(key)
        .cloned()
        .ok_or_else(|| SolarError::not_found("solar.error.node.translation_missing"))
}
