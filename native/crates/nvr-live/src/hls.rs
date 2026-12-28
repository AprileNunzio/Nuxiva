use nuxiva_nvr_core::valid_id;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HlsError {
    Empty,
    InvalidName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub id: String,
    pub duration_ms: u32,
}

pub fn playlist(entries: &[PlaylistEntry], first_sequence: u64) -> Result<String, HlsError> {
    if entries.is_empty() {
        return Err(HlsError::Empty);
    }
    if entries.iter().any(|e| !valid_id(&e.id)) {
        return Err(HlsError::InvalidName);
    }
    let longest = entries.iter().map(|e| e.duration_ms).max().unwrap_or(1000);
    let target = longest
        .saturating_add(999)
        .checked_div(1000)
        .unwrap_or(1)
        .max(1);
    let mut lines = vec![
        "#EXTM3U".to_owned(),
        "#EXT-X-VERSION:7".to_owned(),
        format!("#EXT-X-TARGETDURATION:{target}"),
        format!("#EXT-X-MEDIA-SEQUENCE:{first_sequence}"),
    ];
    for e in entries {
        let secs = e.duration_ms.checked_div(1000).unwrap_or(0);
        let millis = e.duration_ms.checked_rem(1000).unwrap_or(0);
        lines.push(format!("#EXTINF:{secs}.{millis:03},"));
        lines.push(format!("{}.m4s", e.id));
    }
    lines.push(String::new());
    let out = lines.join("\n");
    Ok(out)
}
