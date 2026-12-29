use serde::Serialize;
use solar_domain::{SolarError, SolarResult};

use crate::phase::{Phase, phase_at};
use crate::widget::Widget;

pub const GRID_COLS: u8 = 12;
pub const GRID_ROWS: u8 = 6;
const MAX_WIDGETS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    widgets: Vec<Widget>,
}

#[derive(Serialize)]
struct Entry<'a> {
    #[serde(flatten)]
    widget: &'a Widget,
    phase: Phase,
}

#[derive(Serialize)]
struct Snapshot<'a> {
    cols: u8,
    rows: u8,
    now_ms: u64,
    widgets: Vec<Entry<'a>>,
}

const fn within_grid(w: &Widget) -> bool {
    let p = w.placement;
    p.width > 0
        && p.height > 0
        && (p.col as u16).saturating_add(p.width as u16) <= GRID_COLS as u16
        && (p.row as u16).saturating_add(p.height as u16) <= GRID_ROWS as u16
}

fn overlaps(a: &Widget, b: &Widget) -> bool {
    let (p, q) = (a.placement, b.placement);
    let apart_x = u16::from(p.col).saturating_add(u16::from(p.width)) <= u16::from(q.col)
        || u16::from(q.col).saturating_add(u16::from(q.width)) <= u16::from(p.col);
    let apart_y = u16::from(p.row).saturating_add(u16::from(p.height)) <= u16::from(q.row)
        || u16::from(q.row).saturating_add(u16::from(q.height)) <= u16::from(p.row);
    !(apart_x || apart_y)
}

impl Board {
    pub fn new(widgets: Vec<Widget>) -> SolarResult<Self> {
        if widgets.len() > MAX_WIDGETS {
            return Err(SolarError::limit("solar.error.widgets.too_many"));
        }
        for (i, w) in widgets.iter().enumerate() {
            if w.visible_ms == 0 || !within_grid(w) {
                return Err(SolarError::invalid("solar.error.widgets.placement"));
            }
            let rest = widgets.get(i.saturating_add(1)..).unwrap_or_default();
            if rest.iter().any(|o| o.id == w.id) {
                return Err(SolarError::conflict("solar.error.widgets.duplicate"));
            }
            if rest.iter().any(|o| overlaps(w, o)) {
                return Err(SolarError::conflict("solar.error.widgets.overlap"));
            }
        }
        Ok(Self { widgets })
    }

    #[must_use]
    pub fn widgets(&self) -> &[Widget] {
        &self.widgets
    }

    #[must_use]
    pub fn snapshot_json(&self, now_ms: u64) -> String {
        let snapshot = Snapshot {
            cols: GRID_COLS,
            rows: GRID_ROWS,
            now_ms,
            widgets: self
                .widgets
                .iter()
                .map(|widget| Entry {
                    widget,
                    phase: phase_at(widget, now_ms),
                })
                .collect(),
        };
        serde_json::to_string(&snapshot)
            .unwrap_or_else(|_| r#"{"error":"solar.error.widgets.encode"}"#.to_owned())
    }
}
