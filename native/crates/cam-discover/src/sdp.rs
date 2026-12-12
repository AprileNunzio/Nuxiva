use nuxiva_cam_proto::Codec;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sdp {
    pub codec: Option<Codec>,
    pub width: u32,
    pub height: u32,
    pub audio: bool,
}

fn dimensions(line: &str) -> Option<(u32, u32)> {
    if let Some(value) = line.strip_prefix("a=x-dimensions:") {
        let (w, h) = value.trim().split_once(',')?;
        return Some((w.trim().parse().ok()?, h.trim().parse().ok()?));
    }
    let value = line.strip_prefix("a=framesize:")?;
    let (w, h) = value.split_whitespace().nth(1)?.split_once('-')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

#[must_use]
pub fn parse(text: &str) -> Option<Sdp> {
    let mut sdp = Sdp::default();
    let mut section = "";
    let mut video_seen = false;
    for line in text.lines().map(str::trim) {
        if let Some(media) = line.strip_prefix("m=") {
            section = media.split_whitespace().next().unwrap_or("");
            sdp.audio |= section == "audio";
            video_seen |= section == "video";
            continue;
        }
        if section == "video" {
            if let Some(map) = line.strip_prefix("a=rtpmap:") {
                let name = map
                    .split_whitespace()
                    .nth(1)
                    .and_then(|n| n.split('/').next());
                if sdp.codec.is_none() {
                    sdp.codec = name.map(Codec::parse);
                }
            }
            if let Some((w, h)) = dimensions(line) {
                sdp.width = w;
                sdp.height = h;
            }
        }
    }
    if video_seen { Some(sdp) } else { None }
}
