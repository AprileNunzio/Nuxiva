#![allow(clippy::needless_pass_by_value)]

use std::collections::BTreeMap;

use nuxiva_synapse_core::{
    BeliefState, CausalGraph, EpisodicIndex, TemporalDebouncer, TruthValue, WorldStateTracker,
    evaluate_cycle, evaluate_predictive_cycle,
};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

#[pyclass(module = "nuxiva_native", name = "RustSynapseEngine")]
#[derive(Debug)]
pub struct RustSynapseEngine {
    graph: CausalGraph,
    episodic: EpisodicIndex,
    tracker: WorldStateTracker,
    debouncer: TemporalDebouncer,
}

#[pymethods]
impl RustSynapseEngine {
    #[new]
    fn new() -> Self {
        Self {
            graph: CausalGraph::with_core_priors(),
            episodic: EpisodicIndex::default(),
            tracker: WorldStateTracker::default(),
            debouncer: TemporalDebouncer::default(),
        }
    }

    fn debounce_event(
        &mut self,
        key: &str,
        confidence: f32,
        now: f64,
        is_p0: bool,
    ) -> &'static str {
        self.debouncer.observe(key, confidence, now, is_p0).as_str()
    }

    fn evaluate_predictive<'py>(
        &mut self,
        py: Python<'py>,
        facts_map: BTreeMap<String, String>,
        details_map: BTreeMap<String, String>,
        current_activity: &str,
        novelty_score: f32,
    ) -> PyResult<Bound<'py, PyDict>> {
        let mut parsed = BTreeMap::new();
        for (k, v) in facts_map {
            parsed.insert(k, TruthValue::from_str_code(&v));
        }
        let pred = evaluate_predictive_cycle(
            &self.graph,
            &mut self.tracker,
            &parsed,
            &details_map,
            current_activity,
            novelty_score,
        );
        self.episodic.record_cycle(pred.evaluation.saved_llm_call);
        let d = PyDict::new(py);
        d.set_item("prediction_error", pred.prediction_error)?;
        d.set_item("skipped_unchanged", pred.skipped_unchanged)?;
        d.set_item("suppressed_cues", pred.suppressed_cues)?;
        d.set_item("route", pred.evaluation.route.as_str())?;
        d.set_item("uncertainty", pred.evaluation.uncertainty)?;
        d.set_item("saved_llm_call", pred.evaluation.saved_llm_call)?;
        d.set_item("total_inquiries", pred.evaluation.total_inquiries)?;
        d.set_item("token_savings_pct", self.episodic.token_savings_pct())?;
        Ok(d)
    }

    fn upsert_edge(&mut self, source: &str, target: &str, weight: f32, origin: &str) {
        self.graph.upsert_edge(source, target, weight, origin);
    }

    fn reinforce(&mut self, source: &str, target: &str, positive: bool) -> Option<f32> {
        self.graph.reinforce(source, target, positive)
    }

    fn remove_edge(&mut self, source: &str, target: &str) -> bool {
        self.graph.remove_edge(source, target)
    }

    fn record_sighting(&mut self, slug: &str, room: &str, companions: Vec<String>, now: f64) {
        self.episodic.record_sighting(slug, room, &companions, now);
    }

    fn recall_person<'py>(
        &self,
        py: Python<'py>,
        slug: &str,
    ) -> PyResult<Option<Bound<'py, PyDict>>> {
        let Some(ep) = self.episodic.recall(slug) else {
            return Ok(None);
        };
        let d = PyDict::new(py);
        d.set_item("slug", &ep.slug)?;
        d.set_item("sightings", ep.sightings)?;
        d.set_item("last_room", &ep.last_room)?;
        d.set_item("last_seen_at", ep.last_seen_at)?;
        d.set_item("top_companions", self.episodic.top_companions(slug, 5))?;
        Ok(Some(d))
    }

    fn evaluate<'py>(
        &mut self,
        py: Python<'py>,
        facts_map: BTreeMap<String, String>,
        details_map: BTreeMap<String, String>,
        novelty_score: f32,
    ) -> PyResult<Bound<'py, PyDict>> {
        let mut parsed = BTreeMap::new();
        for (k, v) in facts_map {
            parsed.insert(k, TruthValue::from_str_code(&v));
        }
        let report = evaluate_cycle(&self.graph, &parsed, &details_map, novelty_score);
        self.episodic.record_cycle(report.saved_llm_call);

        let d = PyDict::new(py);
        d.set_item("route", report.route.as_str())?;
        d.set_item("uncertainty", report.uncertainty)?;
        d.set_item("saved_llm_call", report.saved_llm_call)?;
        d.set_item("total_inquiries", report.total_inquiries)?;
        d.set_item("resolved_count", report.resolved_count)?;
        d.set_item("conflict_count", report.conflict_count)?;
        d.set_item("unknown_count", report.unknown_count)?;
        d.set_item("spawned_background", report.spawned_background)?;

        let inq_list = PyList::empty(py);
        for item in report.inquiries {
            let row = PyDict::new(py);
            row.set_item("key", item.key)?;
            row.set_item("ring", item.ring)?;
            row.set_item("priority", item.priority.as_str())?;
            row.set_item("truth", item.truth.as_str())?;
            row.set_item("confidence", item.confidence)?;
            row.set_item("answer_source", item.answer_source)?;
            row.set_item("detail", item.detail)?;
            inq_list.append(row)?;
        }
        d.set_item("inquiries", inq_list)?;

        let act_list = PyList::empty(py);
        for act in report.activations {
            let row = PyDict::new(py);
            row.set_item("node", act.node)?;
            row.set_item("activation", act.activation)?;
            row.set_item("hops", act.hops)?;
            row.set_item("via", act.via)?;
            act_list.append(row)?;
        }
        d.set_item("activations", act_list)?;

        let (cycles, saved) = self.episodic.stats();
        d.set_item("total_cycles", cycles)?;
        d.set_item("saved_cycles", saved)?;
        d.set_item("token_savings_pct", self.episodic.token_savings_pct())?;
        Ok(d)
    }

    fn edges<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let out = PyList::empty(py);
        for edge in self.graph.edges() {
            let row = PyDict::new(py);
            row.set_item("source", edge.source)?;
            row.set_item("target", edge.target)?;
            row.set_item("weight", edge.weight)?;
            row.set_item("confirmations", edge.confirmations)?;
            row.set_item("rejections", edge.rejections)?;
            row.set_item("origin", edge.origin)?;
            out.append(row)?;
        }
        Ok(out)
    }
}

#[pyfunction]
pub fn synapse_belief_truth(pairs: Vec<(String, f32)>, target: &str) -> (&'static str, f32) {
    let belief = BeliefState::from_pairs(pairs);
    (
        belief.truth_for(target, 0.70, 0.20).as_str(),
        belief.entropy(),
    )
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustSynapseEngine>()?;
    m.add_function(wrap_pyfunction!(synapse_belief_truth, m)?)?;
    Ok(())
}
