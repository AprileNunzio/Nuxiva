use solar_domain::{SolarError, SolarResult};
use solar_guard::Risk;

use crate::agent::ToolRunner;
use crate::model::ToolCall;
use crate::plan::Plan;

pub trait Oracle: Send + Sync {
    fn risk(&self, call: &ToolCall) -> Risk;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    pub id: String,
    pub output: Option<String>,
    pub error_key: Option<String>,
    pub ok: bool,
}

pub fn execute_plan(
    plan: &Plan,
    approved: bool,
    oracle: &dyn Oracle,
    tools: &dyn ToolRunner,
) -> SolarResult<Vec<StepReport>> {
    let order = plan.order()?;
    let needs_approval = plan
        .steps
        .iter()
        .any(|s| oracle.risk(&s.call) >= Risk::Files);
    if needs_approval && !approved {
        return Err(SolarError::denied("solar.error.plan.needs_approval"));
    }
    let mut reports = Vec::new();
    for index in order {
        let Some(step) = plan.steps.get(index) else {
            continue;
        };
        let result = tools.invoke(&step.call);
        let report = match result {
            Ok(text) => {
                let met = step
                    .expect_contains
                    .as_ref()
                    .is_none_or(|needle| text.contains(needle.as_str()));
                StepReport {
                    id: step.id.clone(),
                    output: Some(text),
                    error_key: (!met).then(|| "solar.error.plan.criterion".to_owned()),
                    ok: met,
                }
            }
            Err(e) => StepReport {
                id: step.id.clone(),
                output: None,
                error_key: Some(e.key().to_owned()),
                ok: false,
            },
        };
        let ok = report.ok;
        reports.push(report);
        if !ok {
            break;
        }
    }
    Ok(reports)
}
