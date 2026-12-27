use nuxiva_pilot_core::scrub_pii;

#[must_use]
pub fn scrub_outbound_utf8(payload: &[u8]) -> (Vec<u8>, u32) {
    match core::str::from_utf8(payload) {
        Ok(text) => {
            let report = scrub_pii(text);
            (report.sanitized_text.into_bytes(), report.redacted_count)
        }
        Err(_) => (payload.to_vec(), 0),
    }
}
