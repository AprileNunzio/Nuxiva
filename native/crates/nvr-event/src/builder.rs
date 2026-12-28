use std::collections::BTreeMap;

use nuxiva_nvr_track::Change;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventConfig {
    pub update_every_ms: u64,
    pub min_score_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    New,
    Update,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub camera: String,
    pub label: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub score_permille: u16,
    pub best_frame_ms: u64,
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub kind: NoticeKind,
    pub event: Event,
}

#[derive(Debug, Clone)]
pub struct EventBuilder {
    camera: String,
    config: EventConfig,
    last_notice: BTreeMap<u64, u64>,
}

impl EventBuilder {
    #[must_use]
    pub fn new(camera: &str, config: EventConfig) -> Self {
        Self {
            camera: camera.to_owned(),
            config,
            last_notice: BTreeMap::new(),
        }
    }

    fn event_of(&self, t: &nuxiva_nvr_track::Track, end_ms: u64) -> Event {
        Event {
            id: format!("{}-{}-{}", self.camera, t.first_ms, t.id),
            camera: self.camera.clone(),
            label: t.class.clone(),
            start_ms: t.first_ms,
            end_ms,
            score_permille: t.max_score,
            best_frame_ms: t.best_ms,
            origin: "internal".to_owned(),
        }
    }

    pub fn apply(&mut self, now_ms: u64, changes: &[Change]) -> Vec<Notice> {
        let mut out = Vec::new();
        for change in changes {
            match change {
                Change::Confirmed(t) => {
                    if t.max_score < self.config.min_score_permille {
                        continue;
                    }
                    self.last_notice.insert(t.id, now_ms);
                    out.push(Notice {
                        kind: NoticeKind::New,
                        event: self.event_of(t, now_ms),
                    });
                }
                Change::Updated(t) => {
                    let Some(last) = self.last_notice.get(&t.id).copied() else {
                        continue;
                    };
                    if now_ms.saturating_sub(last) >= self.config.update_every_ms {
                        self.last_notice.insert(t.id, now_ms);
                        out.push(Notice {
                            kind: NoticeKind::Update,
                            event: self.event_of(t, now_ms),
                        });
                    }
                }
                Change::Lost(t) => {
                    if self.last_notice.remove(&t.id).is_some() {
                        out.push(Notice {
                            kind: NoticeKind::End,
                            event: self.event_of(t, t.last_ms),
                        });
                    }
                }
            }
        }
        out
    }
}
