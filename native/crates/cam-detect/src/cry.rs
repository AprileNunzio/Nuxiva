use serde::Serialize;

const MIN_RATE: u32 = 8000;
const MAX_RATE: u32 = 48000;
const MIN_SECONDS: usize = 2;
const MAX_SECONDS: usize = 30;
const FRAME_MS: usize = 50;
const MIN_RMS: f32 = 0.02;
fn band_freqs() -> impl Iterator<Item = f32> {
    (12u8..=32).map(|k| f32::from(k) * 25.0)
}

fn low_freqs() -> impl Iterator<Item = f32> {
    (3u8..=10).map(|k| f32::from(k) * 20.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Cry {
    pub confidence: f32,
}

fn goertzel(frame: &[f32], rate: f32, freq: f32) -> f32 {
    let k = (2.0 * std::f32::consts::PI * freq) / rate;
    let coeff = 2.0 * k.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for x in frame {
        let s = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    s1 * s1 + s2 * s2 - coeff * s1 * s2
}

fn rms(frame: &[f32]) -> f32 {
    let n = f32::from(u16::try_from(frame.len()).unwrap_or(u16::MAX)).max(1.0);
    (frame.iter().map(|x| x * x).sum::<f32>() / n).sqrt()
}

fn voiced(frame: &[f32], rate: f32) -> bool {
    if rms(frame) < MIN_RMS {
        return false;
    }
    let total: f32 = frame.iter().map(|x| x * x).sum();
    let n = f32::from(u16::try_from(frame.len()).unwrap_or(u16::MAX)).max(1.0);
    let band: f32 = band_freqs()
        .map(|f| goertzel(frame, rate, f))
        .fold(0.0, f32::max)
        * 2.0
        / n;
    let harmonic: f32 = band_freqs()
        .map(|f| goertzel(frame, rate, f * 2.0))
        .fold(0.0, f32::max)
        * 2.0
        / n;
    let low: f32 = low_freqs()
        .map(|f| goertzel(frame, rate, f))
        .fold(0.0, f32::max)
        * 2.0
        / n;
    total > 0.0 && band / total > 0.18 && harmonic / total > 0.01 && band > low * 2.0
}

#[must_use]
pub fn detect(samples: &[f32], rate: u32) -> Option<Cry> {
    if !(MIN_RATE..=MAX_RATE).contains(&rate) || samples.iter().any(|s| !s.is_finite()) {
        return None;
    }
    let per_second = usize::try_from(rate).ok()?;
    if samples.len() < per_second.saturating_mul(MIN_SECONDS)
        || samples.len() > per_second.saturating_mul(MAX_SECONDS)
    {
        return None;
    }
    let size = per_second.saturating_mul(FRAME_MS) / 1000;
    let frames: Vec<&[f32]> = samples.chunks_exact(size.max(1)).collect();
    let flags: Vec<bool> = frames
        .iter()
        .map(|f| {
            voiced(
                f,
                f32::from(u16::try_from(rate / 4).unwrap_or(u16::MAX)) * 4.0,
            )
        })
        .collect();
    let total = flags.len();
    let hits = flags.iter().filter(|v| **v).count();
    let transitions = flags.windows(2).filter(|w| w.first() != w.get(1)).count();
    if total == 0 {
        return None;
    }
    let share = f32::from(u16::try_from(hits).unwrap_or(u16::MAX))
        / f32::from(u16::try_from(total).unwrap_or(u16::MAX));
    let bursty = transitions >= 2;
    ((0.25..=0.95).contains(&share) && bursty).then(|| Cry {
        confidence: (0.5 + share / 2.0).clamp(0.0, 1.0),
    })
}
