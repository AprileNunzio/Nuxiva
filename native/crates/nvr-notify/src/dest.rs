#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestError {
    Scheme,
    Host,
    NotAllowed,
}

pub fn validate_destination(url: &str, allowed_hosts: &[String]) -> Result<(), DestError> {
    let rest = url.strip_prefix("https://").ok_or(DestError::Scheme)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty()
        || authority.contains('@')
        || authority
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(DestError::Host);
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if allowed_hosts.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
        Ok(())
    } else {
        Err(DestError::NotAllowed)
    }
}
