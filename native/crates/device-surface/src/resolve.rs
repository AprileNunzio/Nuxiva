use serde::Serialize;
use serde_json::{Value, json};

use crate::model::{Grants, Input, Listening, Overlay, Platform};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Surface {
    pub platform: Platform,
    pub overlay: Overlay,
    pub listening: Listening,
    pub input: Input,
    pub always_on_display: bool,
    pub min_text_sp: u32,
    pub notes: Vec<&'static str>,
}

fn overlay(platform: Platform, grants: Grants) -> Overlay {
    match platform {
        Platform::WallPanel => Overlay::Ambient,
        _ if grants.overlay_window => Overlay::Window,
        Platform::Tv => Overlay::Ambient,
        _ => Overlay::Notification,
    }
}

fn listening(platform: Platform, grants: Grants, notes: &mut Vec<&'static str>) -> Listening {
    if !grants.microphone {
        notes.push("surface.note.no_microphone");
        return Listening::None;
    }
    match platform {
        Platform::Tv => {
            notes.push("surface.note.tv_no_background_listen");
            if grants.remote_mic {
                Listening::PushToTalk
            } else if grants.screen_on {
                Listening::ForegroundOnly
            } else {
                Listening::None
            }
        }
        _ if grants.foreground_service && grants.battery_ok => Listening::Background,
        _ if grants.screen_on => {
            notes.push("surface.note.foreground_only");
            Listening::ForegroundOnly
        }
        _ => {
            notes.push("surface.note.push_to_talk_fallback");
            Listening::PushToTalk
        }
    }
}

#[must_use]
pub fn resolve(platform: Platform, grants: Grants) -> Surface {
    let mut notes = Vec::new();
    let listening = listening(platform, grants, &mut notes);
    Surface {
        platform,
        overlay: overlay(platform, grants),
        listening,
        input: if platform == Platform::Tv {
            Input::Dpad
        } else {
            Input::Touch
        },
        always_on_display: platform == Platform::WallPanel,
        min_text_sp: if platform == Platform::Tv { 24 } else { 14 },
        notes,
    }
}

#[must_use]
pub fn scopes(surface: &Surface) -> Vec<&'static str> {
    let mut out = vec!["telemetry.report", "display.render", "audio.play"];
    if matches!(
        surface.listening,
        Listening::Background | Listening::ForegroundOnly | Listening::PushToTalk
    ) {
        out.push("audio.capture");
    }
    out.push(if surface.listening == Listening::Background {
        "os.background_listen"
    } else {
        "os.background_listen.absent"
    });
    out.sort_unstable();
    out
}

#[must_use]
pub fn declaration(surface: &Surface) -> Value {
    json!({
        "platform": surface.platform,
        "overlay": surface.overlay,
        "listening": surface.listening,
        "input": surface.input,
        "scopes": scopes(surface),
        "notes": surface.notes,
    })
}
