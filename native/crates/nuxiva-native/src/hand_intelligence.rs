use std::sync::Mutex;

use nuxiva_hand_intelligence::{
    AlgorithmFeedback, HandAlgoRouter, HandKinematics, HandTaskContext, RoutingDecision,
    analyze_hand,
};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
struct HandAnalysisItem {
    kinematics: HandKinematics,
    routing: RoutingDecision,
}

#[derive(Serialize)]
struct FrameAnalysisOutput {
    hands: Vec<HandAnalysisItem>,
}

#[pyclass(module = "nuxiva_native")]
#[derive(Debug)]
pub struct RustHandIntelligence {
    router: Mutex<HandAlgoRouter>,
}

#[pymethods]
impl RustHandIntelligence {
    #[new]
    #[pyo3(signature = (default_algorithm = "nuxiva_hand_intelligence"))]
    fn new(default_algorithm: &str) -> Self {
        Self {
            router: Mutex::new(HandAlgoRouter::new(default_algorithm)),
        }
    }

    fn register_candidate(&self, context_json: &str, algorithm_id: &str) -> PyResult<()> {
        let context: HandTaskContext =
            serde_json::from_str(context_json).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let mut router = self
            .router
            .lock()
            .map_err(|_| PyRuntimeError::new_err("state is poisoned"))?;
        router.register_candidate(context, algorithm_id);
        Ok(())
    }

    fn record_feedback(
        &self,
        context_json: &str,
        algorithm_id: &str,
        success: bool,
        latency_ms: f32,
    ) -> PyResult<()> {
        let context: HandTaskContext =
            serde_json::from_str(context_json).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let mut router = self
            .router
            .lock()
            .map_err(|_| PyRuntimeError::new_err("state is poisoned"))?;
        router.record_feedback(&AlgorithmFeedback {
            context,
            algorithm_id: algorithm_id.to_owned(),
            success,
            latency_ms,
        });
        Ok(())
    }

    fn analyze_frame_json(&self, frame_json: &str) -> PyResult<String> {
        let frame = nuxiva_gesture_core::wire::frame_from_json(frame_json)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let router = self
            .router
            .lock()
            .map_err(|_| PyRuntimeError::new_err("state is poisoned"))?;
        let visible = frame.hands.len();
        let hands = frame
            .hands
            .iter()
            .map(|hand| {
                let kinematics = analyze_hand(hand);
                let routing = router.route(&kinematics, visible);
                HandAnalysisItem {
                    kinematics,
                    routing,
                }
            })
            .collect();
        serde_json::to_string(&FrameAnalysisOutput { hands })
            .map_err(|e| PyRuntimeError::new_err(e.to_string()))
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustHandIntelligence>()?;
    Ok(())
}
