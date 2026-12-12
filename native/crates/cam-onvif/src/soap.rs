pub const NS_DEVICE: &str = "http://www.onvif.org/ver10/device/wsdl";
pub const NS_MEDIA: &str = "http://www.onvif.org/ver10/media/wsdl";
pub const NS_SCHEMA: &str = "http://www.onvif.org/ver10/schema";

#[must_use]
pub fn envelope(header: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope \
xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\">{header}<s:Body>{body}</s:Body></s:Envelope>"
    )
}

#[must_use]
pub fn system_date_time() -> String {
    format!("<GetSystemDateAndTime xmlns=\"{NS_DEVICE}\"/>")
}

#[must_use]
pub fn device_information() -> String {
    format!("<GetDeviceInformation xmlns=\"{NS_DEVICE}\"/>")
}

#[must_use]
pub fn capabilities() -> String {
    format!("<GetCapabilities xmlns=\"{NS_DEVICE}\"><Category>All</Category></GetCapabilities>")
}

#[must_use]
pub fn profiles() -> String {
    format!("<GetProfiles xmlns=\"{NS_MEDIA}\"/>")
}

#[must_use]
pub fn stream_uri(token: &str) -> String {
    format!(
        "<GetStreamUri xmlns=\"{NS_MEDIA}\"><StreamSetup><Stream xmlns=\"{NS_SCHEMA}\">RTP-Unicast</Stream>\
<Transport xmlns=\"{NS_SCHEMA}\"><Protocol>RTSP</Protocol></Transport></StreamSetup>\
<ProfileToken>{}</ProfileToken></GetStreamUri>",
        crate::xml::escape(token)
    )
}

#[must_use]
pub fn snapshot_uri(token: &str) -> String {
    format!(
        "<GetSnapshotUri xmlns=\"{NS_MEDIA}\"><ProfileToken>{}</ProfileToken></GetSnapshotUri>",
        crate::xml::escape(token)
    )
}

#[must_use]
pub fn get_encoder(token: &str) -> String {
    format!(
        "<GetVideoEncoderConfiguration xmlns=\"{NS_MEDIA}\"><ConfigurationToken>{}</ConfigurationToken></GetVideoEncoderConfiguration>",
        crate::xml::escape(token)
    )
}
