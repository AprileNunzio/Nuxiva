use nuxiva_cam_onvif::soap::NS_SCHEMA;
use nuxiva_cam_onvif::xml::escape;

pub const NS_PTZ: &str = "http://www.onvif.org/ver20/ptz/wsdl";

fn vector(pan: f32, tilt: f32, zoom: f32) -> String {
    format!(
        "<PanTilt xmlns=\"{NS_SCHEMA}\" x=\"{pan:.3}\" y=\"{tilt:.3}\"/><Zoom xmlns=\"{NS_SCHEMA}\" x=\"{zoom:.3}\"/>"
    )
}

#[must_use]
pub fn continuous_move(profile: &str, pan: f32, tilt: f32, zoom: f32) -> String {
    format!(
        "<ContinuousMove xmlns=\"{NS_PTZ}\"><ProfileToken>{}</ProfileToken><Velocity>{}</Velocity></ContinuousMove>",
        escape(profile),
        vector(pan, tilt, zoom)
    )
}

#[must_use]
pub fn absolute_move(profile: &str, pan: f32, tilt: f32, zoom: f32) -> String {
    format!(
        "<AbsoluteMove xmlns=\"{NS_PTZ}\"><ProfileToken>{}</ProfileToken><Position>{}</Position></AbsoluteMove>",
        escape(profile),
        vector(pan, tilt, zoom)
    )
}

#[must_use]
pub fn stop(profile: &str) -> String {
    format!(
        "<Stop xmlns=\"{NS_PTZ}\"><ProfileToken>{}</ProfileToken><PanTilt>true</PanTilt><Zoom>true</Zoom></Stop>",
        escape(profile)
    )
}

#[must_use]
pub fn get_presets(profile: &str) -> String {
    format!(
        "<GetPresets xmlns=\"{NS_PTZ}\"><ProfileToken>{}</ProfileToken></GetPresets>",
        escape(profile)
    )
}

#[must_use]
pub fn goto_preset(profile: &str, preset: &str) -> String {
    format!(
        "<GotoPreset xmlns=\"{NS_PTZ}\"><ProfileToken>{}</ProfileToken><PresetToken>{}</PresetToken></GotoPreset>",
        escape(profile),
        escape(preset)
    )
}

#[must_use]
pub fn set_preset(profile: &str, name: &str) -> String {
    format!(
        "<SetPreset xmlns=\"{NS_PTZ}\"><ProfileToken>{}</ProfileToken><PresetName>{}</PresetName></SetPreset>",
        escape(profile),
        escape(name)
    )
}

#[must_use]
pub fn remove_preset(profile: &str, preset: &str) -> String {
    format!(
        "<RemovePreset xmlns=\"{NS_PTZ}\"><ProfileToken>{}</ProfileToken><PresetToken>{}</PresetToken></RemovePreset>",
        escape(profile),
        escape(preset)
    )
}
