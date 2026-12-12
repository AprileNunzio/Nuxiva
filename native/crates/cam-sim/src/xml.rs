use crate::config::SimConfig;

pub fn system_time(offset: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let t = now.saturating_add(offset);
    let days = t.div_euclid(86_400);
    let rest = t.rem_euclid(86_400);
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.saturating_sub(era.saturating_mul(146_097));
    let yoe = doe
        .saturating_sub(doe / 1460)
        .saturating_add(doe / 36_524)
        .saturating_sub(doe / 146_096)
        / 365;
    let doy = doe.saturating_sub(
        365_i64
            .saturating_mul(yoe)
            .saturating_add(yoe / 4)
            .saturating_sub(yoe / 100),
    );
    let mp = 5_i64.saturating_mul(doy).saturating_add(2) / 153;
    let day = doy
        .saturating_sub(153_i64.saturating_mul(mp).saturating_add(2) / 5)
        .saturating_add(1);
    let month = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    let year = yoe
        .saturating_add(era.saturating_mul(400))
        .saturating_add(i64::from(month <= 2));
    format!(
        "<tds:GetSystemDateAndTimeResponse><tds:SystemDateAndTime><tt:UTCDateTime><tt:Time><tt:Hour>{}</tt:Hour>\
<tt:Minute>{}</tt:Minute><tt:Second>{}</tt:Second></tt:Time><tt:Date><tt:Year>{year}</tt:Year>\
<tt:Month>{month}</tt:Month><tt:Day>{day}</tt:Day></tt:Date></tt:UTCDateTime></tds:SystemDateAndTime>\
</tds:GetSystemDateAndTimeResponse>",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

pub fn device_info(config: &SimConfig) -> String {
    format!(
        "<tds:GetDeviceInformationResponse><tds:Manufacturer>{}</tds:Manufacturer><tds:Model>{}</tds:Model>\
<tds:FirmwareVersion>1.0.7</tds:FirmwareVersion><tds:SerialNumber>SN0001</tds:SerialNumber>\
</tds:GetDeviceInformationResponse>",
        config.vendor, config.model
    )
}

pub fn capabilities(http_port: u16) -> String {
    let base = format!("http://127.0.0.1:{http_port}/onvif");
    format!(
        "<tds:GetCapabilitiesResponse><tds:Capabilities><tt:Media><tt:XAddr>{base}/media_service</tt:XAddr></tt:Media>\
<tt:PTZ><tt:XAddr>{base}/ptz_service</tt:XAddr></tt:PTZ><tt:Events><tt:XAddr>{base}/events_service</tt:XAddr></tt:Events>\
</tds:Capabilities></tds:GetCapabilitiesResponse>"
    )
}

pub fn profiles(config: &SimConfig) -> String {
    let mut out = String::from("<trt:GetProfilesResponse>");
    for p in &config.profiles {
        let audio = if p.audio {
            "<tt:AudioEncoderConfiguration token=\"a\"><tt:Name>a</tt:Name></tt:AudioEncoderConfiguration>"
        } else {
            ""
        };
        let ptz = if p.ptz {
            "<tt:PTZConfiguration token=\"p\"><tt:Name>p</tt:Name></tt:PTZConfiguration>"
        } else {
            ""
        };
        out.push_str(&format!(
            "<trt:Profiles token=\"{t}\" fixed=\"true\"><tt:Name>{n}</tt:Name><tt:VideoEncoderConfiguration token=\"v{t}\">\
<tt:Name>v</tt:Name><tt:Encoding>{c}</tt:Encoding><tt:Resolution><tt:Width>{w}</tt:Width><tt:Height>{h}</tt:Height></tt:Resolution>\
<tt:RateControl><tt:FrameRateLimit>{f}</tt:FrameRateLimit><tt:BitrateLimit>{b}</tt:BitrateLimit></tt:RateControl>\
</tt:VideoEncoderConfiguration>{audio}{ptz}</trt:Profiles>",
            t = p.token, n = p.name, c = p.codec, w = p.width, h = p.height, f = p.fps, b = p.bitrate
        ));
    }
    out.push_str("</trt:GetProfilesResponse>");
    out
}

pub fn stream_uri(config: &SimConfig, token: &str, rtsp_port: u16) -> String {
    let path = config
        .profiles
        .iter()
        .find(|p| p.token == token)
        .map_or("/none", |p| p.path.as_str());
    format!(
        "<trt:GetStreamUriResponse><trt:MediaUri><tt:Uri>rtsp://127.0.0.1:{rtsp_port}{path}</tt:Uri></trt:MediaUri></trt:GetStreamUriResponse>"
    )
}

pub fn envelope(body: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\" \
xmlns:tds=\"http://www.onvif.org/ver10/device/wsdl\" xmlns:trt=\"http://www.onvif.org/ver10/media/wsdl\" \
xmlns:tt=\"http://www.onvif.org/ver10/schema\"><s:Body>{body}</s:Body></s:Envelope>"
    )
}

pub fn fault() -> String {
    envelope(
        "<s:Fault><s:Code><s:Value>s:Sender</s:Value><s:Subcode><s:Value>ter:NotAuthorized</s:Value></s:Subcode></s:Code><s:Reason><s:Text>Sender not Authorized</s:Text></s:Reason></s:Fault>",
    )
}

pub fn encoder_config(config: &SimConfig, token: &str) -> String {
    let Some(p) = config
        .profiles
        .iter()
        .find(|p| format!("v{}", p.token) == token)
    else {
        return fault();
    };
    format!(
        "<trt:GetVideoEncoderConfigurationResponse><trt:Configuration token=\"{token}\"><tt:Name>v</tt:Name><tt:UseCount>1</tt:UseCount>\
<tt:Encoding>{c}</tt:Encoding><tt:Resolution><tt:Width>{w}</tt:Width><tt:Height>{h}</tt:Height></tt:Resolution><tt:Quality>5</tt:Quality>\
<tt:RateControl><tt:FrameRateLimit>{f}</tt:FrameRateLimit><tt:EncodingInterval>1</tt:EncodingInterval><tt:BitrateLimit>{b}</tt:BitrateLimit></tt:RateControl>\
<tt:H264><tt:GovLength>50</tt:GovLength><tt:H264Profile>Main</tt:H264Profile></tt:H264>\
<tt:Multicast><tt:Address><tt:Type>IPv4</tt:Type><tt:IPv4Address>0.0.0.0</tt:IPv4Address></tt:Address><tt:Port>0</tt:Port><tt:TTL>1</tt:TTL><tt:AutoStart>false</tt:AutoStart></tt:Multicast>\
<tt:SessionTimeout>PT60S</tt:SessionTimeout></trt:Configuration></trt:GetVideoEncoderConfigurationResponse>",
        c = p.codec,
        w = p.width,
        h = p.height,
        f = p.fps,
        b = p.bitrate
    )
}
