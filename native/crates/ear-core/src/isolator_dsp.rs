use std::f32::consts::PI;
use std::fmt;
use std::sync::Arc;

use realfft::num_complex::Complex32;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

pub const WB_RATE: usize = 16_000;
pub const WB_N_FFT: usize = 640;
pub const WB_HOP: usize = 160;
pub const WB_BINS: usize = WB_N_FFT / 2 + 1;
pub const WB_PAD_LEFT: usize = WB_N_FFT - WB_HOP;
pub const WB_DEFAULT_LOOKAHEAD: usize = 2;
pub const WB_MAX_LOOKAHEAD: usize = 8;

const GAIN_FLOOR_RMS: f32 = 1e-5;
const GAIN_TARGET_RMS: f32 = 0.04;
const GAIN_MAX: f32 = 10.0;
const GAIN_ATTACK: f32 = 0.12;
const GAIN_RELEASE: f32 = 0.55;
const ENERGY_EPS: f32 = 1e-12;
const DEFAULT_MIN_RETENTION: f32 = 0.18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeMode {
    Dry,
    Hybrid,
    Isolated,
}

impl ProbeMode {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Dry => "dry",
            Self::Hybrid => "hybrid",
            Self::Isolated => "isolated",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IsolatorConfig {
    pub suppression_level: f32,
    pub attenuation_limit_db: Option<f32>,
    pub input_gain_guard: bool,
    pub lookahead_frames: usize,
}

impl Default for IsolatorConfig {
    fn default() -> Self {
        Self {
            suppression_level: 100.0,
            attenuation_limit_db: Some(18.0),
            input_gain_guard: true,
            lookahead_frames: WB_DEFAULT_LOOKAHEAD,
        }
    }
}

impl IsolatorConfig {
    #[must_use]
    pub fn sanitized(self) -> Self {
        let suppression_level = if self.suppression_level.is_finite() {
            self.suppression_level.clamp(0.0, 100.0)
        } else {
            100.0
        };
        let attenuation_limit_db = self.attenuation_limit_db.and_then(|db| {
            if db.is_finite() && db >= 0.0 {
                Some(db.clamp(0.0, 60.0))
            } else {
                None
            }
        });
        let lookahead_frames = self.lookahead_frames.min(WB_MAX_LOOKAHEAD);
        Self {
            suppression_level,
            attenuation_limit_db,
            input_gain_guard: self.input_gain_guard,
            lookahead_frames,
        }
    }

    #[must_use]
    pub fn wet_mix(self) -> f32 {
        let base = (self.suppression_level / 100.0).clamp(0.0, 1.0);
        match self.attenuation_limit_db {
            Some(db) => {
                let cap = 1.0 - 10.0_f32.powf(-db / 20.0);
                base.min(cap.clamp(0.0, 1.0))
            }
            None => base,
        }
    }

    #[must_use]
    pub fn algorithmic_delay_samples(self) -> usize {
        WB_PAD_LEFT.saturating_add(self.lookahead_frames.saturating_mul(WB_HOP))
    }
}

#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn periodic_hann_640() -> Vec<f32> {
    (0..WB_N_FFT)
        .map(|i| {
            let phase = 2.0 * PI * i as f32 / WB_N_FFT as f32;
            0.5 - 0.5 * phase.cos()
        })
        .collect()
}

#[must_use]
pub fn exact_ola_inv_env_640() -> Vec<f32> {
    let win = periodic_hann_640();
    let mut env = vec![0.0_f64; WB_HOP];
    let mut start = 0_usize;
    while start < WB_N_FFT {
        let end = start.saturating_add(WB_HOP).min(WB_N_FFT);
        for (slot, w) in env.iter_mut().zip(win.get(start..end).unwrap_or_default()) {
            let wd = f64::from(*w);
            *slot += wd * wd;
        }
        start = start.saturating_add(WB_HOP);
    }
    #[allow(clippy::cast_possible_truncation)]
    env.into_iter()
        .map(|v| if v > 1e-12 { (1.0 / v) as f32 } else { 1.0 })
        .collect()
}

#[derive(Debug, Clone)]
pub struct AnalyzedFrame {
    pub x_in_ri: Vec<f32>,
    pub x_apply_ri: Vec<f32>,
    pub emit: bool,
    pub frame_pos: u64,
}

pub struct IsolatorFrontend {
    config: IsolatorConfig,
    wet: f32,
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    win: Vec<f32>,
    inv_env: Vec<f32>,
    c_hist: Vec<f32>,
    ola_delta: Vec<f32>,
    raw_fifo: Vec<f32>,
    gain_fifo: Vec<f32>,
    gain: f32,
    next_gain: f32,
    x_fifo: Vec<Vec<f32>>,
    frame_pos: u64,
    fft_buf: Vec<f32>,
    spec_buf: Vec<Complex32>,
    ifft_buf: Vec<f32>,
    last_raw_aligned: Vec<f32>,
    last_gain_aligned: Vec<f32>,
}

impl fmt::Debug for IsolatorFrontend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IsolatorFrontend")
            .field("config", &self.config)
            .field("frame_pos", &self.frame_pos)
            .finish_non_exhaustive()
    }
}

impl IsolatorFrontend {
    #[must_use]
    pub fn new(config: IsolatorConfig) -> Self {
        let config = config.sanitized();
        let wet = config.wet_mix();
        let mut planner = RealFftPlanner::<f32>::new();
        let delay = config.algorithmic_delay_samples();
        let raw_len = WB_PAD_LEFT.saturating_add(
            config
                .lookahead_frames
                .saturating_add(1)
                .saturating_mul(WB_HOP),
        );
        let gain_len = delay.saturating_add(WB_HOP);
        Self {
            config,
            wet,
            forward: planner.plan_fft_forward(WB_N_FFT),
            inverse: planner.plan_fft_inverse(WB_N_FFT),
            win: periodic_hann_640(),
            inv_env: exact_ola_inv_env_640(),
            c_hist: vec![0.0; WB_PAD_LEFT],
            ola_delta: vec![0.0; WB_N_FFT],
            raw_fifo: vec![0.0; raw_len],
            gain_fifo: vec![1.0; gain_len],
            gain: 1.0,
            next_gain: 1.0,
            x_fifo: Vec::with_capacity(config.lookahead_frames.saturating_add(2)),
            frame_pos: 0,
            fft_buf: vec![0.0; WB_N_FFT],
            spec_buf: vec![Complex32::new(0.0, 0.0); WB_BINS],
            ifft_buf: vec![0.0; WB_N_FFT],
            last_raw_aligned: vec![0.0; WB_HOP],
            last_gain_aligned: vec![1.0; WB_HOP],
        }
    }

    #[must_use]
    pub fn config(&self) -> IsolatorConfig {
        self.config
    }

    #[must_use]
    pub fn wet(&self) -> f32 {
        self.wet
    }

    #[must_use]
    pub fn algorithmic_delay_samples(&self) -> usize {
        self.config.algorithmic_delay_samples()
    }

    pub fn reset(&mut self) {
        self.c_hist.fill(0.0);
        self.ola_delta.fill(0.0);
        self.raw_fifo.fill(0.0);
        self.gain_fifo.fill(1.0);
        self.gain = 1.0;
        self.next_gain = 1.0;
        self.x_fifo.clear();
        self.frame_pos = 0;
        self.last_raw_aligned.fill(0.0);
        self.last_gain_aligned.fill(1.0);
    }

    #[allow(clippy::cast_precision_loss)]
    fn apply_guard(&mut self, frame: &[f32]) -> Vec<f32> {
        let mut clean = vec![0.0_f32; WB_HOP];
        for (dst, src) in clean.iter_mut().zip(frame) {
            *dst = if src.is_finite() { *src } else { 0.0 };
        }
        if !self.config.input_gain_guard {
            self.last_gain_aligned.fill(1.0);
            return clean;
        }
        let g0 = self.gain;
        let g1 = self.next_gain;
        self.gain = g1;
        let denom = WB_HOP.saturating_sub(1).max(1) as f32;
        let mut gain_ramp = vec![1.0_f32; WB_HOP];
        for (idx, slot) in gain_ramp.iter_mut().enumerate() {
            let t = idx as f32 / denom;
            *slot = g0 + (g1 - g0) * t;
        }
        let rms = rms_f32(&clean);
        let target = if rms > GAIN_FLOOR_RMS {
            (GAIN_TARGET_RMS / rms.max(1e-6)).clamp(1.0, GAIN_MAX)
        } else {
            1.0
        };
        let alpha = if target > g0 {
            GAIN_ATTACK
        } else {
            GAIN_RELEASE
        };
        self.next_gain += (target - self.next_gain) * alpha;
        shift_fifo(&mut self.gain_fifo, &gain_ramp);
        if let Some(head) = self.gain_fifo.get(..WB_HOP) {
            self.last_gain_aligned.copy_from_slice(head);
        }
        for (sample, g) in clean.iter_mut().zip(&gain_ramp) {
            *sample *= *g;
        }
        clean
    }

    pub fn analyze_hop(&mut self, frame: &[f32]) -> AnalyzedFrame {
        let guarded = self.apply_guard(frame);
        let hist_len = self.c_hist.len();
        if let Some(dst) = self.fft_buf.get_mut(..hist_len) {
            dst.copy_from_slice(&self.c_hist);
        }
        if let Some(dst) = self.fft_buf.get_mut(hist_len..WB_N_FFT) {
            dst.copy_from_slice(&guarded);
        }
        shift_fifo(&mut self.c_hist, &guarded);
        for (slot, w) in self.fft_buf.iter_mut().zip(&self.win) {
            *slot *= *w;
        }
        let _ = self.forward.process(&mut self.fft_buf, &mut self.spec_buf);

        let mut x_in_ri = Vec::with_capacity(WB_BINS.saturating_mul(2));
        for c in &self.spec_buf {
            x_in_ri.push(c.re);
            x_in_ri.push(c.im);
        }

        shift_fifo(&mut self.raw_fifo, &guarded);
        if let Some(head) = self.raw_fifo.get(..WB_HOP) {
            self.last_raw_aligned.copy_from_slice(head);
        }

        let pos = self.frame_pos;
        self.frame_pos = self.frame_pos.saturating_add(1);

        self.x_fifo.push(x_in_ri.clone());
        let (x_apply_ri, emit) = if self.x_fifo.len() <= self.config.lookahead_frames {
            (vec![0.0_f32; WB_BINS.saturating_mul(2)], false)
        } else {
            (self.x_fifo.remove(0), true)
        };

        AnalyzedFrame {
            x_in_ri,
            x_apply_ri,
            emit,
            frame_pos: pos,
        }
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn synthesize_hop(&mut self, delta_ri: &[f32], emit: bool) -> Vec<f32> {
        if !emit || delta_ri.len() < WB_BINS.saturating_mul(2) {
            return vec![0.0_f32; WB_HOP];
        }
        for (idx, slot) in self.spec_buf.iter_mut().enumerate() {
            let re = delta_ri.get(idx.saturating_mul(2)).copied().unwrap_or(0.0);
            let im = delta_ri
                .get(idx.saturating_mul(2).saturating_add(1))
                .copied()
                .unwrap_or(0.0);
            *slot = Complex32::new(
                if re.is_finite() { re } else { 0.0 },
                if im.is_finite() { im } else { 0.0 },
            );
        }
        if let Some(first) = self.spec_buf.first_mut() {
            first.im = 0.0;
        }
        if let Some(last) = self.spec_buf.last_mut() {
            last.im = 0.0;
        }
        let _ = self.inverse.process(&mut self.spec_buf, &mut self.ifft_buf);
        let scale = 1.0 / WB_N_FFT as f32;
        for ((ola, sample), w) in self.ola_delta.iter_mut().zip(&self.ifft_buf).zip(&self.win) {
            *ola += *sample * scale * *w;
        }

        let mut out = vec![0.0_f32; WB_HOP];
        for i in 0..WB_HOP {
            let d = self.ola_delta.get(i).copied().unwrap_or(0.0)
                * self.inv_env.get(i).copied().unwrap_or(1.0);
            let raw = self.last_raw_aligned.get(i).copied().unwrap_or(0.0);
            let g = self
                .last_gain_aligned
                .get(i)
                .copied()
                .unwrap_or(1.0)
                .max(1e-6);
            let mixed = (raw + self.wet * d) / g;
            if let Some(slot) = out.get_mut(i) {
                *slot = if mixed.is_finite() {
                    mixed.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
            }
        }
        let tail_start = WB_HOP;
        let keep = WB_N_FFT.saturating_sub(WB_HOP);
        self.ola_delta.copy_within(tail_start..WB_N_FFT, 0);
        if let Some(clear) = self.ola_delta.get_mut(keep..WB_N_FFT) {
            clear.fill(0.0);
        }
        out
    }
}

fn shift_fifo(fifo: &mut [f32], incoming: &[f32]) {
    let n = incoming.len();
    let len = fifo.len();
    if n == 0 || len == 0 {
        return;
    }
    if n >= len {
        let start = n.saturating_sub(len);
        if let Some(src) = incoming.get(start..) {
            fifo.copy_from_slice(src);
        }
        return;
    }
    fifo.copy_within(n..len, 0);
    let tail = len.saturating_sub(n);
    if let Some(dst) = fifo.get_mut(tail..) {
        dst.copy_from_slice(incoming);
    }
}

#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn rms_f32(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|s| {
            let v = if s.is_finite() { f64::from(*s) } else { 0.0 };
            v * v
        })
        .sum();
    #[allow(clippy::cast_possible_truncation)]
    ((sum / samples.len() as f64).sqrt() as f32)
}

#[must_use]
pub fn energy_drop_guard(
    isolated: &[f32],
    fallback: &[f32],
    min_retention: f32,
) -> (Vec<f32>, bool) {
    let n = isolated.len().min(fallback.len());
    if n == 0 {
        return (Vec::new(), false);
    }
    let iso_slice = isolated.get(..n).unwrap_or_default();
    let fb_slice = fallback.get(..n).unwrap_or_default();
    let min_ret = if min_retention.is_finite() {
        min_retention.clamp(0.02, 0.9)
    } else {
        DEFAULT_MIN_RETENTION
    };
    let fb_rms = rms_f32(fb_slice);
    let iso_rms = rms_f32(iso_slice);
    if fb_rms < 1e-4 {
        return (iso_slice.to_vec(), false);
    }
    let retention = iso_rms / fb_rms.max(ENERGY_EPS);
    if retention >= min_ret {
        return (iso_slice.to_vec(), false);
    }
    let iso_weight = (retention / min_ret).clamp(0.0, 1.0);
    let fb_weight = 1.0 - iso_weight;
    let blended = iso_slice
        .iter()
        .zip(fb_slice)
        .map(|(a, b)| {
            let va = if a.is_finite() { *a } else { 0.0 };
            let vb = if b.is_finite() { *b } else { 0.0 };
            (va * iso_weight + vb * fb_weight).clamp(-1.0, 1.0)
        })
        .collect();
    (blended, true)
}

#[must_use]
pub fn snr_probe_mode(audio: &[f32], noise_rms: f32) -> (ProbeMode, f32) {
    let speech_rms = rms_f32(audio);
    let floor = if noise_rms.is_finite() {
        noise_rms.max(1e-5)
    } else {
        1e-4
    };
    let snr_db = 20.0 * (speech_rms.max(1e-6) / floor).log10();
    let mode = if snr_db >= 18.0 {
        ProbeMode::Dry
    } else if snr_db >= 8.0 {
        ProbeMode::Hybrid
    } else {
        ProbeMode::Isolated
    };
    (mode, snr_db)
}
