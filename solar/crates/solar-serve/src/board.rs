use solar_console::WidgetSource;
use solar_widgets::Board;

use crate::apps::{self, SharedApps};
use crate::live::Live;

#[derive(Debug)]
pub struct BoardSource {
    pub board: Board,
    pub live: Live,
    pub apps: SharedApps,
}

impl WidgetSource for BoardSource {
    fn widgets_json(&self, now_ms: u64) -> String {
        if !apps::lock(&self.apps).is_running(apps::WIDGETS) {
            return r#"{"error":"solar.error.apps.stopped"}"#.to_owned();
        }
        self.board.snapshot_json(now_ms)
    }

    fn data_json(&self, now_ms: u64) -> String {
        match self.live.data(now_ms) {
            Ok(mut value) => {
                let registry = apps::lock(&self.apps);
                if let Some(map) = value.as_object_mut() {
                    for (key, id) in [
                        ("nodes", apps::NODES),
                        ("memory", apps::MEMORY),
                        ("events", apps::EVENTS),
                    ] {
                        if !registry.is_running(id) {
                            map.remove(key);
                        }
                    }
                }
                value.to_string()
            }
            Err(e) => format!(r#"{{"error":"{}"}}"#, e.key()),
        }
    }
}
