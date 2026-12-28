use std::sync::{Arc, Mutex};

use nuxiva_nvr_infer::{Detection, Detector, Frame, InferError};
use nuxiva_nvr_onnx::OnnxDetector;

pub type Slot = Arc<Mutex<Option<Detection>>>;

#[derive(Debug)]
pub struct MotionDetector {
    slot: Slot,
}

impl MotionDetector {
    #[must_use]
    pub const fn new(slot: Slot) -> Self {
        Self { slot }
    }
}

impl Detector for MotionDetector {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "motion"
    }

    fn detect(&mut self, _: &Frame<'_>) -> Result<Vec<Detection>, InferError> {
        let guard = self.slot.lock().map_err(|_| InferError::Unavailable)?;
        Ok(guard.iter().cloned().collect())
    }
}

#[derive(Debug, Clone)]
pub struct SharedDetector {
    inner: Arc<Mutex<OnnxDetector>>,
}

impl SharedDetector {
    #[must_use]
    pub fn new(detector: OnnxDetector) -> Self {
        Self {
            inner: Arc::new(Mutex::new(detector)),
        }
    }
}

impl Detector for SharedDetector {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "onnx"
    }

    fn detect(&mut self, frame: &Frame<'_>) -> Result<Vec<Detection>, InferError> {
        let mut guard = self.inner.lock().map_err(|_| InferError::Unavailable)?;
        guard.detect(frame)
    }
}
