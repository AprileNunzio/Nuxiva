use serde::{Deserialize, Serialize};

use crate::error::{GateError, GateResult};

pub const MAX_SIDE: usize = 256;
const MIN_THRESHOLD: u32 = 12;
const NOISE_MULT: u32 = 3;
const NOISE_SCALE: u32 = 16;
const LIGHT_PERCENT: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateConfig {
    pub width: usize,
    pub height: usize,
    pub min_permille: usize,
    pub confirm_frames: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Quiet,
    Motion { permille: usize },
    LightChange,
}

#[derive(Debug, Clone)]
pub struct Gate {
    config: GateConfig,
    background: Vec<u8>,
    roi: Vec<bool>,
    roi_cells: usize,
    noise: u32,
    streak: u32,
    primed: bool,
    bbox: Option<[u16; 4]>,
}

impl Gate {
    pub fn new(config: GateConfig, roi: Option<Vec<bool>>) -> GateResult<Self> {
        let cells = config
            .width
            .checked_mul(config.height)
            .ok_or(GateError::Dimensions)?;
        if config.width == 0
            || config.height == 0
            || config.width > MAX_SIDE
            || config.height > MAX_SIDE
            || config.min_permille == 0
            || config.min_permille > 1000
            || config.confirm_frames == 0
        {
            return Err(GateError::Dimensions);
        }
        let roi = roi.unwrap_or_else(|| vec![true; cells]);
        if roi.len() != cells {
            return Err(GateError::Roi);
        }
        let roi_cells = roi.iter().filter(|c| **c).count();
        if roi_cells == 0 {
            return Err(GateError::Roi);
        }
        Ok(Self {
            config,
            background: vec![0; cells],
            roi,
            roi_cells,
            noise: 0,
            streak: 0,
            primed: false,
            bbox: None,
        })
    }

    #[must_use]
    pub const fn noise(&self) -> u32 {
        self.noise
    }

    #[must_use]
    pub const fn bbox(&self) -> Option<[u16; 4]> {
        self.bbox
    }

    fn threshold(&self) -> u32 {
        self.noise
            .saturating_mul(NOISE_MULT)
            .checked_div(NOISE_SCALE)
            .unwrap_or(0)
            .max(MIN_THRESHOLD)
    }

    fn scale_box(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> [u16; 4] {
        let sx = |v: usize| {
            u16::try_from(
                v.saturating_mul(1000)
                    .checked_div(self.config.width)
                    .unwrap_or(0),
            )
            .unwrap_or(1000)
        };
        let sy = |v: usize| {
            u16::try_from(
                v.saturating_mul(1000)
                    .checked_div(self.config.height)
                    .unwrap_or(0),
            )
            .unwrap_or(1000)
        };
        let left = sx(x0);
        let top = sy(y0);
        let right = sx(x1.saturating_add(1)).min(1000);
        let bottom = sy(y1.saturating_add(1)).min(1000);
        [
            left,
            top,
            right.saturating_sub(left).max(1),
            bottom.saturating_sub(top).max(1),
        ]
    }

    pub fn observe(&mut self, frame: &[u8]) -> GateResult<Verdict> {
        if frame.len() != self.background.len() {
            return Err(GateError::Frame);
        }
        if !self.primed {
            self.background.copy_from_slice(frame);
            self.primed = true;
            return Ok(Verdict::Quiet);
        }
        let threshold = self.threshold();
        let mut changed = 0usize;
        let mut diff_sum = 0u64;
        let width = self.config.width;
        let mut span: Option<(usize, usize, usize, usize)> = None;
        for (index, ((cur, bg), inside)) in frame
            .iter()
            .zip(&self.background)
            .zip(&self.roi)
            .enumerate()
        {
            if !*inside {
                continue;
            }
            let d = u32::from(cur.abs_diff(*bg));
            diff_sum = diff_sum.saturating_add(u64::from(d));
            if d > threshold {
                changed = changed.saturating_add(1);
                let x = index.checked_rem(width).unwrap_or(0);
                let y = index.checked_div(width).unwrap_or(0);
                span = Some(match span {
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                    None => (x, y, x, y),
                });
            }
        }
        self.bbox = span.map(|(x0, y0, x1, y1)| self.scale_box(x0, y0, x1, y1));
        let permille = changed
            .saturating_mul(1000)
            .checked_div(self.roi_cells)
            .unwrap_or(0);
        if changed.saturating_mul(100) > self.roi_cells.saturating_mul(LIGHT_PERCENT) {
            self.background.copy_from_slice(frame);
            self.streak = 0;
            return Ok(Verdict::LightChange);
        }
        if permille >= self.config.min_permille {
            self.streak = self.streak.saturating_add(1);
            if self.streak >= self.config.confirm_frames {
                return Ok(Verdict::Motion { permille });
            }
            return Ok(Verdict::Quiet);
        }
        self.streak = 0;
        let cells = u64::try_from(self.roi_cells).unwrap_or(u64::MAX);
        let mean = diff_sum
            .saturating_mul(u64::from(NOISE_SCALE))
            .checked_div(cells)
            .map_or(0, |m| u32::try_from(m).unwrap_or(u32::MAX));
        self.noise = self
            .noise
            .saturating_mul(7)
            .saturating_add(mean)
            .checked_div(8)
            .unwrap_or(0);
        for (bg, cur) in self.background.iter_mut().zip(frame) {
            let delta = i16::from(*cur)
                .saturating_sub(i16::from(*bg))
                .checked_div(8)
                .unwrap_or(0);
            *bg = u8::try_from(i16::from(*bg).saturating_add(delta)).unwrap_or(*cur);
        }
        Ok(Verdict::Quiet)
    }
}
