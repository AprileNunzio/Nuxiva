use std::fs;
use std::path::Path;
use std::time::Instant;

use nuxiva_nvr_calibrate::ModelClass;
use nuxiva_nvr_infer::{Detector, Frame};
use nuxiva_nvr_models::{ModelCard, Registry};
use nuxiva_nvr_onnx::OnnxDetector;

use crate::pipeline::SIDE;

pub const MODEL_FILE: &str = "yolox_nano.onnx";
pub const MODEL_SHA256: &str = "c789161ed43c8269fcd4e67c67eeeb4e80c622da2eb296a20bc6007bd18a0b7d";
const MAX_MODEL_BYTES: u64 = 64 * 1024 * 1024;
const MIN_SCORE: f32 = 0.3;
const BENCH_RUNS: u32 = 3;

#[must_use]
pub fn card() -> ModelCard {
    ModelCard {
        name: "yolox_nano".to_owned(),
        version: "0.1.1rc0".to_owned(),
        license: "Apache-2.0".to_owned(),
        source: "https://github.com/Megvii-BaseDetection/YOLOX".to_owned(),
        sha256: MODEL_SHA256.to_owned(),
        dataset: "COCO 2017".to_owned(),
        classes: ["person", "vehicle", "animal", "package"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        input_width: 416,
        input_height: 416,
        class: ModelClass::Light,
        quantized: false,
    }
}

#[must_use]
pub fn load(dir: &Path) -> Option<OnnxDetector> {
    let path = dir.join(MODEL_FILE);
    if fs::metadata(&path).ok()?.len() > MAX_MODEL_BYTES {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    let card = card();
    Registry::new().register(card.clone()).ok()?;
    card.verify(&bytes).ok()?;
    OnnxDetector::load(&bytes, SIDE, MIN_SCORE).ok()
}

pub fn bench(detector: &mut OnnxDetector) -> u32 {
    let data = vec![114u8; SIDE.saturating_mul(SIDE).saturating_mul(3)];
    let side = u16::try_from(SIDE).unwrap_or(0);
    let frame = Frame {
        width: side,
        height: side,
        data: &data,
    };
    let start = Instant::now();
    let mut done = 0u32;
    for _ in 0..BENCH_RUNS {
        if detector.detect(&frame).is_ok() {
            done = done.saturating_add(1);
        }
    }
    let millis = u64::try_from(start.elapsed().as_millis())
        .unwrap_or(u64::MAX)
        .max(1);
    u32::try_from(
        u64::from(done)
            .saturating_mul(1000)
            .checked_div(millis)
            .unwrap_or(0),
    )
    .unwrap_or(u32::MAX)
}
