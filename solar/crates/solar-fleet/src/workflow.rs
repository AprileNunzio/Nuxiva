use std::collections::{BTreeMap, BTreeSet};

use solar_domain::{SolarError, SolarResult};

const MAX_STEPS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StepId(pub String);

#[derive(Debug, Clone)]
pub struct Step {
    pub id: StepId,
    pub deps: Vec<StepId>,
    pub executor: String,
    pub budget: u64,
}

#[derive(Debug, Clone)]
pub struct Workflow {
    steps: Vec<Step>,
}

impl Workflow {
    pub fn new(steps: Vec<Step>) -> SolarResult<Self> {
        if steps.is_empty() || steps.len() > MAX_STEPS {
            return Err(SolarError::limit("solar.error.workflow.size"));
        }
        let ids: BTreeSet<&StepId> = steps.iter().map(|s| &s.id).collect();
        if ids.len() != steps.len() {
            return Err(SolarError::invalid("solar.error.workflow.duplicate"));
        }
        if steps
            .iter()
            .any(|s| s.deps.iter().any(|d| !ids.contains(d) || *d == s.id))
        {
            return Err(SolarError::invalid("solar.error.workflow.dependency"));
        }
        let workflow = Self { steps };
        workflow.order()?;
        Ok(workflow)
    }

    pub fn order(&self) -> SolarResult<Vec<&StepId>> {
        let mut done: BTreeSet<&StepId> = BTreeSet::new();
        let mut out = Vec::with_capacity(self.steps.len());
        while out.len() < self.steps.len() {
            let next = self
                .steps
                .iter()
                .filter(|s| !done.contains(&s.id) && s.deps.iter().all(|d| done.contains(d)))
                .map(|s| &s.id)
                .min()
                .ok_or_else(|| SolarError::invalid("solar.error.workflow.cycle"))?;
            done.insert(next);
            out.push(next);
        }
        Ok(out)
    }

    #[must_use]
    pub fn step(&self, id: &StepId) -> Option<&Step> {
        self.steps.iter().find(|s| &s.id == id)
    }
}

#[derive(Debug)]
pub struct WorkflowRun<'a> {
    workflow: &'a Workflow,
    completed: BTreeMap<StepId, String>,
    spent: u64,
}

impl<'a> WorkflowRun<'a> {
    #[must_use]
    pub const fn new(workflow: &'a Workflow) -> Self {
        Self {
            workflow,
            completed: BTreeMap::new(),
            spent: 0,
        }
    }

    pub fn complete(&mut self, id: &StepId, verifier: &str, cost: u64) -> SolarResult<()> {
        let step = self
            .workflow
            .step(id)
            .ok_or_else(|| SolarError::not_found("solar.error.workflow.unknown_step"))?;
        if self.completed.contains_key(id) {
            return Err(SolarError::conflict("solar.error.workflow.already_done"));
        }
        if !step.deps.iter().all(|d| self.completed.contains_key(d)) {
            return Err(SolarError::denied("solar.error.workflow.deps_pending"));
        }
        if verifier.is_empty() || verifier == step.executor {
            return Err(SolarError::denied("solar.error.workflow.self_verification"));
        }
        if cost > step.budget {
            return Err(SolarError::limit("solar.error.workflow.step_budget"));
        }
        self.spent = self.spent.saturating_add(cost);
        self.completed.insert(id.clone(), verifier.to_owned());
        Ok(())
    }

    #[must_use]
    pub fn finished(&self) -> bool {
        self.completed.len() == self.workflow.steps.len()
    }

    #[must_use]
    pub const fn spent(&self) -> u64 {
        self.spent
    }
}
