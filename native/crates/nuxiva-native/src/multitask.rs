use multitask_core::{
    Config, Keyed, Lexicon, MAX_INPUT_BYTES, MAX_STATE_BYTES, Proposal, SplitError, assess,
    enumerated, language, validate,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

const MAX_PROPOSAL_BYTES: usize = 32 * 1024;
const MAX_CONFIG_BYTES: usize = 4 * 1024;
const MAX_GAPS: usize = 96;

fn fail(error: SplitError) -> PyErr {
    PyValueError::new_err(error.code())
}

fn sized(text: &str, config_json: &str) -> PyResult<Config> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(fail(SplitError::InputTooLarge));
    }
    if config_json.len() > MAX_CONFIG_BYTES {
        return Err(fail(SplitError::InvalidConfig));
    }
    Config::from_json(config_json).map_err(fail)
}

fn encode<T: serde::Serialize>(value: &T) -> PyResult<String> {
    serde_json::to_string(value).map_err(|_| fail(SplitError::InvalidState))
}

#[pyfunction]
fn multitask_assess(
    py: Python<'_>,
    text: &str,
    lang: &str,
    state_json: &str,
    key_hex: &str,
    config_json: &str,
) -> PyResult<String> {
    let config = sized(text, config_json)?;
    let lang = language(lang).map_err(fail)?;
    let lexicon = Lexicon::from_json(state_json).map_err(fail)?;
    let keyed = Keyed::from_hex(key_hex).map_err(fail)?;
    let found = py
        .detach(|| assess(text, &lang, &lexicon, &keyed, &config))
        .map_err(fail)?;
    encode(&found)
}

#[pyfunction]
fn multitask_validate(
    py: Python<'_>,
    text: &str,
    proposal_json: &str,
    config_json: &str,
) -> PyResult<String> {
    let config = sized(text, config_json)?;
    if proposal_json.len() > MAX_PROPOSAL_BYTES {
        return Err(fail(SplitError::InvalidProposal));
    }
    let proposal: Proposal =
        serde_json::from_str(proposal_json).map_err(|_| fail(SplitError::InvalidProposal))?;
    let plan = py
        .detach(|| validate(text, &proposal, &config))
        .map_err(fail)?;
    encode(&plan)
}

#[pyfunction]
fn multitask_enumerated(py: Python<'_>, text: &str, config_json: &str) -> PyResult<String> {
    let config = sized(text, config_json)?;
    let plan = py.detach(|| enumerated(text, &config)).map_err(fail)?;
    encode(&plan)
}

#[pyfunction]
#[pyo3(signature = (state_json, key_hex, lang, text, gaps_json, config_json))]
fn multitask_learn(
    py: Python<'_>,
    state_json: &str,
    key_hex: &str,
    lang: &str,
    text: &str,
    gaps_json: Option<&str>,
    config_json: &str,
) -> PyResult<String> {
    let config = sized(text, config_json)?;
    if state_json.len() > MAX_STATE_BYTES {
        return Err(fail(SplitError::InvalidState));
    }
    let lang = language(lang).map_err(fail)?;
    let keyed = Keyed::from_hex(key_hex).map_err(fail)?;
    let mut lexicon = Lexicon::from_json(state_json).map_err(fail)?;
    let gaps: Option<Vec<String>> = match gaps_json {
        Some(raw) if raw.len() <= MAX_PROPOSAL_BYTES => {
            Some(serde_json::from_str(raw).map_err(|_| fail(SplitError::InvalidProposal))?)
        }
        Some(_) => return Err(fail(SplitError::InvalidProposal)),
        None => None,
    };
    if gaps
        .as_ref()
        .is_some_and(|g| g.len() > MAX_GAPS || g.iter().any(|t| t.len() > 64))
    {
        return Err(fail(SplitError::InvalidProposal));
    }
    py.detach(|| lexicon.learn(&lang, text, gaps.as_deref(), &keyed, &config));
    lexicon.to_json().map_err(fail)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(multitask_assess, m)?)?;
    m.add_function(wrap_pyfunction!(multitask_validate, m)?)?;
    m.add_function(wrap_pyfunction!(multitask_enumerated, m)?)?;
    m.add_function(wrap_pyfunction!(multitask_learn, m)?)?;
    Ok(())
}
