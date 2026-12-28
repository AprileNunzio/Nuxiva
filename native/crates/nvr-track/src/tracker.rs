use nuxiva_nvr_infer::Detection;
use serde::{Deserialize, Serialize};

pub const MAX_TRACKS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackerConfig {
    pub min_hits: u32,
    pub max_age_ms: u64,
    pub match_iou_permille: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: u64,
    pub class: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub hits: u32,
    pub first_ms: u64,
    pub last_ms: u64,
    pub max_score: u16,
    pub best_ms: u64,
    pub confirmed: bool,
    dx: i32,
    dy: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Confirmed(Track),
    Updated(Track),
    Lost(Track),
}

#[derive(Debug, Clone)]
pub struct Tracker {
    config: TrackerConfig,
    tracks: Vec<Track>,
    next_id: u64,
}

fn clamp(value: i32) -> u16 {
    u16::try_from(value.clamp(0, 1000)).unwrap_or(0)
}

fn iou_permille(t: &Track, d: &Detection) -> u64 {
    let left = i64::from(t.x).max(i64::from(d.x));
    let top = i64::from(t.y).max(i64::from(d.y));
    let right = (i64::from(t.x).saturating_add(i64::from(t.w)))
        .min(i64::from(d.x).saturating_add(i64::from(d.w)));
    let bottom = (i64::from(t.y).saturating_add(i64::from(t.h)))
        .min(i64::from(d.y).saturating_add(i64::from(d.h)));
    let inter = u64::try_from(right.saturating_sub(left).max(0))
        .unwrap_or(0)
        .saturating_mul(u64::try_from(bottom.saturating_sub(top).max(0)).unwrap_or(0));
    let area_t = u64::from(t.w).saturating_mul(u64::from(t.h));
    let area_d = u64::from(d.w).saturating_mul(u64::from(d.h));
    let union = area_t.saturating_add(area_d).saturating_sub(inter);
    inter.saturating_mul(1000).checked_div(union).unwrap_or(0)
}

impl Tracker {
    #[must_use]
    pub const fn new(config: TrackerConfig) -> Self {
        Self {
            config,
            tracks: Vec::new(),
            next_id: 1,
        }
    }

    #[must_use]
    pub fn active(&self) -> &[Track] {
        &self.tracks
    }

    fn predicted(track: &Track) -> Track {
        let mut p = track.clone();
        p.x = clamp(i32::from(track.x).saturating_add(track.dx));
        p.y = clamp(i32::from(track.y).saturating_add(track.dy));
        p
    }

    pub fn update(&mut self, now_ms: u64, detections: &[Detection]) -> Vec<Change> {
        let mut changes = Vec::new();
        let mut used = vec![false; detections.len()];
        let mut pairs: Vec<(u64, usize, usize)> = Vec::new();
        for (ti, track) in self.tracks.iter().enumerate() {
            let guess = Self::predicted(track);
            for (di, det) in detections.iter().enumerate() {
                if det.class != track.class {
                    continue;
                }
                let score = iou_permille(&guess, det);
                if score >= self.config.match_iou_permille {
                    pairs.push((score, ti, di));
                }
            }
        }
        pairs.sort_by(|a, b| b.cmp(a));
        let mut matched = vec![false; self.tracks.len()];
        for (_, ti, di) in pairs {
            let (Some(m), Some(u)) = (matched.get_mut(ti), used.get_mut(di)) else {
                continue;
            };
            if *m || *u {
                continue;
            }
            let (Some(track), Some(det)) = (self.tracks.get_mut(ti), detections.get(di)) else {
                continue;
            };
            *m = true;
            *u = true;
            track.dx = i32::from(det.x).saturating_sub(i32::from(track.x));
            track.dy = i32::from(det.y).saturating_sub(i32::from(track.y));
            track.x = det.x;
            track.y = det.y;
            track.w = det.w;
            track.h = det.h;
            track.hits = track.hits.saturating_add(1);
            track.last_ms = now_ms;
            if det.score_permille >= track.max_score {
                track.max_score = det.score_permille;
                track.best_ms = now_ms;
            }
            if !track.confirmed && track.hits >= self.config.min_hits {
                track.confirmed = true;
                changes.push(Change::Confirmed(track.clone()));
            } else if track.confirmed {
                changes.push(Change::Updated(track.clone()));
            }
        }
        for (det, taken) in detections.iter().zip(&used) {
            if *taken || self.tracks.len() >= MAX_TRACKS {
                continue;
            }
            let mut track = Track {
                id: self.next_id,
                class: det.class.clone(),
                x: det.x,
                y: det.y,
                w: det.w,
                h: det.h,
                hits: 1,
                first_ms: now_ms,
                last_ms: now_ms,
                max_score: det.score_permille,
                best_ms: now_ms,
                confirmed: false,
                dx: 0,
                dy: 0,
            };
            self.next_id = self.next_id.saturating_add(1);
            if self.config.min_hits <= 1 {
                track.confirmed = true;
                changes.push(Change::Confirmed(track.clone()));
            }
            self.tracks.push(track);
        }
        let max_age = self.config.max_age_ms;
        let mut kept = Vec::with_capacity(self.tracks.len());
        for track in self.tracks.drain(..) {
            if now_ms.saturating_sub(track.last_ms) > max_age {
                if track.confirmed {
                    changes.push(Change::Lost(track));
                }
            } else {
                kept.push(track);
            }
        }
        self.tracks = kept;
        changes
    }
}
