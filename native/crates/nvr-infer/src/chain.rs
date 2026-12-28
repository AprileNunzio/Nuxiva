use crate::detection::{Detection, Frame, Thresholds};
use crate::nms::suppress;

pub const NMS_IOU_PERMILLE: u64 = 500;
pub const MAX_DETECTIONS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InferError {
    Unavailable,
    BadFrame,
    BadOutput,
    NoProvider,
}

impl InferError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Unavailable => "nvr.infer.unavailable",
            Self::BadFrame => "nvr.infer.bad_frame",
            Self::BadOutput => "nvr.infer.bad_output",
            Self::NoProvider => "nvr.infer.no_provider",
        }
    }
}

pub trait Detector {
    fn name(&self) -> &str;
    fn detect(&mut self, frame: &Frame<'_>) -> Result<Vec<Detection>, InferError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainOutcome {
    pub provider: String,
    pub detections: Vec<Detection>,
    pub fell_back: bool,
}

pub struct ProviderChain {
    providers: Vec<Box<dyn Detector>>,
    thresholds: Thresholds,
}

impl core::fmt::Debug for ProviderChain {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ProviderChain")
            .field("providers", &self.providers.len())
            .finish_non_exhaustive()
    }
}

impl ProviderChain {
    #[must_use]
    pub fn new(providers: Vec<Box<dyn Detector>>, thresholds: Thresholds) -> Self {
        Self {
            providers,
            thresholds,
        }
    }

    pub fn run(&mut self, frame: &Frame<'_>) -> Result<ChainOutcome, InferError> {
        let expected = usize::from(frame.width).saturating_mul(usize::from(frame.height));
        if frame.width == 0 || frame.height == 0 || frame.data.len() < expected {
            return Err(InferError::BadFrame);
        }
        let mut fell_back = false;
        for provider in &mut self.providers {
            match provider.detect(frame) {
                Ok(raw) => {
                    if raw.len() > MAX_DETECTIONS || raw.iter().any(|d| !d.valid()) {
                        fell_back = true;
                        continue;
                    }
                    let passed: Vec<Detection> = raw
                        .into_iter()
                        .filter(|d| self.thresholds.passes(d))
                        .collect();
                    return Ok(ChainOutcome {
                        provider: provider.name().to_owned(),
                        detections: suppress(passed, NMS_IOU_PERMILLE),
                        fell_back,
                    });
                }
                Err(InferError::BadFrame) => return Err(InferError::BadFrame),
                Err(_) => fell_back = true,
            }
        }
        Err(InferError::NoProvider)
    }
}
