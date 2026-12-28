use std::sync::{Arc, Mutex};

use nuxiva_nvr_calibrate::CameraPlan;
use nuxiva_nvr_event::{EventBuilder, EventConfig, Notice};
use nuxiva_nvr_gate::{Gate, GateConfig, Verdict};
use nuxiva_nvr_infer::{Detection, Detector, Frame, ProviderChain, Thresholds};
use nuxiva_nvr_track::{Tracker, TrackerConfig};

use crate::error::{ArgoError, ArgoResult};
use crate::provider::{MotionDetector, Slot};

pub const GRID_W: usize = 64;
pub const GRID_H: usize = 36;
pub const SIDE: usize = 416;
const MIN_PERMILLE: usize = 8;
const CONFIRM_FRAMES: u32 = 2;
const MOTION_BASE: u16 = 500;

pub struct Pipeline {
    gate: Gate,
    chain: ProviderChain,
    tracker: Tracker,
    builder: EventBuilder,
    slot: Slot,
}

impl core::fmt::Debug for Pipeline {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Pipeline").finish_non_exhaustive()
    }
}

impl Pipeline {
    pub fn new(
        camera: &str,
        plan: &CameraPlan,
        mut providers: Vec<Box<dyn Detector>>,
        roi: Option<Vec<bool>>,
    ) -> ArgoResult<Self> {
        let gate = Gate::new(
            GateConfig {
                width: GRID_W,
                height: GRID_H,
                min_permille: MIN_PERMILLE,
                confirm_frames: CONFIRM_FRAMES,
            },
            roi,
        )
        .map_err(|_| ArgoError::Config)?;
        let slot: Slot = Arc::new(Mutex::new(None));
        if !plan.analysis {
            providers.clear();
        }
        providers.push(Box::new(MotionDetector::new(Arc::clone(&slot))));
        let thresholds = Thresholds {
            default_permille: 400,
            per_class: std::collections::BTreeMap::new(),
        };
        Ok(Self {
            gate,
            chain: ProviderChain::new(providers, thresholds),
            tracker: Tracker::new(TrackerConfig {
                min_hits: 2,
                max_age_ms: 3_000,
                match_iou_permille: 150,
            }),
            builder: EventBuilder::new(
                camera,
                EventConfig {
                    update_every_ms: 5_000,
                    min_score_permille: 400,
                },
            ),
            slot,
        })
    }

    fn set_slot(&self, value: Option<Detection>) -> ArgoResult<()> {
        let mut guard = self.slot.lock().map_err(|_| ArgoError::Frame)?;
        *guard = value;
        Ok(())
    }

    pub fn step_rgb(&mut self, rgb: &[u8], now_ms: u64) -> ArgoResult<Vec<Notice>> {
        if rgb.len() != SIDE.saturating_mul(SIDE).saturating_mul(3) {
            return Err(ArgoError::Frame);
        }
        let grid = luma_grid(rgb);
        self.step_grid(&grid, Some(rgb), now_ms)
    }

    pub fn step_grid(
        &mut self,
        frame: &[u8],
        rgb: Option<&[u8]>,
        now_ms: u64,
    ) -> ArgoResult<Vec<Notice>> {
        let verdict = self.gate.observe(frame).map_err(|_| ArgoError::Frame)?;
        let detections = match verdict {
            Verdict::Motion { permille } => {
                let [x, y, w, h] = self.gate.bbox().unwrap_or([0, 0, 1000, 1000]);
                let score =
                    MOTION_BASE.saturating_add(u16::try_from(permille.min(500)).unwrap_or(500));
                self.set_slot(Some(Detection {
                    class: "motion".to_owned(),
                    score_permille: score,
                    x,
                    y,
                    w,
                    h,
                }))?;
                let view = match rgb {
                    Some(data) => Frame {
                        width: u16::try_from(SIDE).unwrap_or(0),
                        height: u16::try_from(SIDE).unwrap_or(0),
                        data,
                    },
                    None => Frame {
                        width: u16::try_from(GRID_W).unwrap_or(0),
                        height: u16::try_from(GRID_H).unwrap_or(0),
                        data: frame,
                    },
                };
                let out = self.chain.run(&view);
                self.set_slot(None)?;
                out.map_or_else(|_| Vec::new(), |o| o.detections)
            }
            Verdict::Quiet | Verdict::LightChange => Vec::new(),
        };
        let changes = self.tracker.update(now_ms, &detections);
        Ok(self.builder.apply(now_ms, &changes))
    }
}

#[must_use]
pub fn luma_grid(rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(GRID_W.saturating_mul(GRID_H));
    for gy in 0..GRID_H {
        let y0 = gy.saturating_mul(SIDE).checked_div(GRID_H).unwrap_or(0);
        let y1 = gy
            .saturating_add(1)
            .saturating_mul(SIDE)
            .checked_div(GRID_H)
            .unwrap_or(0)
            .max(y0.saturating_add(1));
        for gx in 0..GRID_W {
            let x0 = gx.saturating_mul(SIDE).checked_div(GRID_W).unwrap_or(0);
            let x1 = gx
                .saturating_add(1)
                .saturating_mul(SIDE)
                .checked_div(GRID_W)
                .unwrap_or(0)
                .max(x0.saturating_add(1));
            let mut sum = 0u64;
            let mut count = 0u64;
            for y in y0..y1 {
                let row = y.saturating_mul(SIDE);
                for x in x0..x1 {
                    let base = row.saturating_add(x).saturating_mul(3);
                    if let Some([r, g, b]) = rgb
                        .get(base..base.saturating_add(3))
                        .and_then(|s| <&[u8; 3]>::try_from(s).ok())
                        .copied()
                    {
                        sum = sum.saturating_add(
                            u64::from(r)
                                .saturating_mul(77)
                                .saturating_add(u64::from(g).saturating_mul(150))
                                .saturating_add(u64::from(b).saturating_mul(29))
                                >> 8,
                        );
                        count = count.saturating_add(1);
                    }
                }
            }
            out.push(u8::try_from(sum.checked_div(count).unwrap_or(0)).unwrap_or(u8::MAX));
        }
    }
    out
}
