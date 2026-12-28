use solar_domain::{SolarError, SolarResult};

pub fn ident(value: &str, max: usize, key: &'static str) -> SolarResult<String> {
    let ok = !value.is_empty()
        && value.len() <= max
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '@' | '/' | '+'))
        && !value.contains("..");
    if ok {
        Ok(value.to_owned())
    } else {
        Err(SolarError::invalid(key))
    }
}

pub fn host(value: &str) -> SolarResult<String> {
    let ok = !value.is_empty()
        && value.len() <= 253
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
        && !value.starts_with(['-', '.'])
        && !value.ends_with(['-', '.'])
        && !value.contains("..");
    if ok {
        Ok(value.to_ascii_lowercase())
    } else {
        Err(SolarError::invalid("solar.error.guard.host"))
    }
}

pub fn line(value: &str, max: usize, key: &'static str) -> SolarResult<String> {
    if value.trim().is_empty() || value.len() > max || value.chars().any(|c| c == '\0') {
        Err(SolarError::invalid(key))
    } else {
        Ok(value.to_owned())
    }
}
