use nuxiva_nvr_infer::{Detection, Detector, Frame, InferError};
use tract_onnx::prelude::*;

use crate::decode::{FIELDS, decode, expected_rows};

type Plan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnnxError {
    Load,
    Shape,
}

pub struct OnnxDetector {
    plan: Plan,
    side: usize,
    min_score: f32,
}

impl core::fmt::Debug for OnnxDetector {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("OnnxDetector")
            .field("side", &self.side)
            .finish_non_exhaustive()
    }
}

impl OnnxDetector {
    pub fn load(model: &[u8], side: usize, min_score: f32) -> Result<Self, OnnxError> {
        let plan = tract_onnx::onnx()
            .model_for_read(&mut std::io::Cursor::new(model))
            .and_then(|m| m.with_input_fact(0, f32::fact([1, 3, side, side]).into()))
            .and_then(InferenceModel::into_optimized)
            .and_then(TypedModel::into_runnable)
            .map_err(|_| OnnxError::Load)?;
        Ok(Self {
            plan,
            side,
            min_score,
        })
    }
}

impl Detector for OnnxDetector {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "onnx"
    }

    fn detect(&mut self, frame: &Frame<'_>) -> Result<Vec<Detection>, InferError> {
        let side = self.side;
        let pixels = side.saturating_mul(side);
        if usize::from(frame.width) != side
            || usize::from(frame.height) != side
            || frame.data.len() < pixels.saturating_mul(3)
        {
            return Err(InferError::BadFrame);
        }
        let mut chw = vec![0f32; pixels.saturating_mul(3)];
        for (i, px) in frame.data.chunks_exact(3).take(pixels).enumerate() {
            let (Some(r), Some(g), Some(b)) = (px.first(), px.get(1), px.get(2)) else {
                continue;
            };
            for (plane, value) in [(0usize, b), (1, g), (2, r)] {
                if let Some(slot) = chw.get_mut(plane.saturating_mul(pixels).saturating_add(i)) {
                    *slot = f32::from(*value);
                }
            }
        }
        let tensor =
            Tensor::from_shape(&[1, 3, side, side], &chw).map_err(|_| InferError::BadOutput)?;
        let result = self
            .plan
            .run(tvec!(tensor.into()))
            .map_err(|_| InferError::Unavailable)?;
        let output = result.first().ok_or(InferError::BadOutput)?;
        let view = output
            .to_array_view::<f32>()
            .map_err(|_| InferError::BadOutput)?;
        let raw: Vec<f32> = view.iter().copied().collect();
        if raw.len() != expected_rows(side).saturating_mul(FIELDS) {
            return Err(InferError::BadOutput);
        }
        Ok(decode(&raw, side, self.min_score))
    }
}
