use std::sync::{Mutex, MutexGuard};

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use remote_ops_core::{
    Decision, Effect, Kind, Ledger, Mode, PinBook, Record, RemoteError, Request, Sealer, Vault,
    classify, decide, normalize, redact, ssh_fingerprint, tls_fingerprint,
};

const MAX_SNAPSHOT_BYTES: usize = 4 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 1024 * 1024;
const MAX_SECRETS: usize = 64;
const MAX_LEDGER_LINES: usize = 200_000;

fn fail(error: RemoteError) -> PyErr {
    PyValueError::new_err(error.code())
}

fn encode<T: serde::Serialize>(value: &T) -> PyResult<String> {
    serde_json::to_string(value).map_err(|_| PyRuntimeError::new_err("remote.encode"))
}

struct State {
    vault: Vault,
    pins: PinBook,
    sealer_key: Vec<u8>,
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustRemoteVault {
    state: Mutex<State>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("State(..)")
    }
}

impl Drop for State {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.sealer_key);
    }
}

impl RustRemoteVault {
    fn lock(&self) -> PyResult<MutexGuard<'_, State>> {
        self.state
            .lock()
            .map_err(|_| PyRuntimeError::new_err("remote.poisoned"))
    }
}

#[pymethods]
impl RustRemoteVault {
    #[new]
    #[pyo3(signature = (key, vault_snapshot=None, pins_snapshot=None))]
    fn new(
        key: &[u8],
        vault_snapshot: Option<&[u8]>,
        pins_snapshot: Option<&[u8]>,
    ) -> PyResult<Self> {
        let too_big = |data: Option<&[u8]>| data.is_some_and(|d| d.len() > MAX_SNAPSHOT_BYTES);
        if too_big(vault_snapshot) || too_big(pins_snapshot) {
            return Err(fail(RemoteError::Invalid("remote.invalid.snapshot")));
        }
        let vault = match vault_snapshot {
            Some(bytes) => {
                Vault::restore(Sealer::from_bytes(key).map_err(fail)?, bytes).map_err(fail)?
            }
            None => Vault::new(Sealer::from_bytes(key).map_err(fail)?),
        };
        let pins = match pins_snapshot {
            Some(bytes) => {
                PinBook::restore(&Sealer::from_bytes(key).map_err(fail)?, bytes).map_err(fail)?
            }
            None => PinBook::new(),
        };
        Ok(Self {
            state: Mutex::new(State {
                vault,
                pins,
                sealer_key: key.to_vec(),
            }),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn store(
        &self,
        id: &str,
        kind: &str,
        host: &str,
        user: &str,
        secret: &[u8],
        ttl_ms: u64,
        max_uses: u32,
        now_ms: u64,
    ) -> PyResult<()> {
        let request = Request {
            id,
            kind: Kind::parse(kind).map_err(fail)?,
            host,
            user,
            secret,
            ttl_ms,
            max_uses,
        };
        self.lock()?.vault.store(&request, now_ms).map_err(fail)
    }

    fn lease<'py>(
        &self,
        py: Python<'py>,
        id: &str,
        host: &str,
        user: &str,
        now_ms: u64,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let lease = self
            .lock()?
            .vault
            .lease(id, host, user, now_ms)
            .map_err(fail)?;
        Ok(PyBytes::new(py, lease.secret()))
    }

    fn revoke(&self, id: &str) -> PyResult<()> {
        self.lock()?.vault.revoke(id).map_err(fail)
    }

    fn revoke_all(&self) -> PyResult<usize> {
        Ok(self.lock()?.vault.revoke_all())
    }

    fn purge(&self, now_ms: u64) -> PyResult<usize> {
        Ok(self.lock()?.vault.purge(now_ms))
    }

    fn erase(&self, id: &str) -> PyResult<()> {
        self.lock()?.vault.erase(id).map_err(fail)
    }

    fn list(&self, now_ms: u64) -> PyResult<String> {
        encode(&self.lock()?.vault.list(now_ms))
    }

    fn snapshot<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self.lock()?.vault.snapshot().map_err(fail)?;
        Ok(PyBytes::new(py, &bytes))
    }

    fn pin(&self, host: &str, port: u32, fingerprint: &str) -> PyResult<()> {
        self.lock()?.pins.pin(host, port, fingerprint).map_err(fail)
    }

    fn pin_replace(&self, host: &str, port: u32, fingerprint: &str) -> PyResult<()> {
        self.lock()?
            .pins
            .replace(host, port, fingerprint)
            .map_err(fail)
    }

    fn pin_forget(&self, host: &str, port: u32) -> PyResult<()> {
        self.lock()?.pins.forget(host, port).map_err(fail)
    }

    fn pin_verify(&self, host: &str, port: u32, fingerprint: &str) -> PyResult<String> {
        let verdict = self
            .lock()?
            .pins
            .verify(host, port, fingerprint)
            .map_err(fail)?;
        let text = encode(&verdict)?;
        Ok(text.trim_matches('"').to_owned())
    }

    fn pin_list(&self) -> PyResult<String> {
        encode(&self.lock()?.pins.list())
    }

    fn pins_snapshot<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let state = self.lock()?;
        let sealer = Sealer::from_bytes(&state.sealer_key).map_err(fail)?;
        let bytes = state.pins.snapshot(&sealer).map_err(fail)?;
        Ok(PyBytes::new(py, &bytes))
    }
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustRemoteLedger {
    inner: Mutex<Ledger>,
}

fn effect_of(raw: &str) -> PyResult<Effect> {
    match raw {
        "read" => Ok(Effect::Read),
        "write" => Ok(Effect::Write),
        "destructive" => Ok(Effect::Destructive),
        _ => Err(fail(RemoteError::Invalid("remote.invalid.effect"))),
    }
}

#[pymethods]
impl RustRemoteLedger {
    #[new]
    #[allow(clippy::needless_pass_by_value)]
    fn new(key: &[u8], lines: Vec<String>) -> PyResult<Self> {
        if lines.len() > MAX_LEDGER_LINES {
            return Err(fail(RemoteError::Invalid("remote.invalid.ledger")));
        }
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let ledger = Ledger::resume(key, &refs).map_err(fail)?;
        Ok(Self {
            inner: Mutex::new(ledger),
        })
    }

    #[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
    fn append(
        &self,
        host: &str,
        user: &str,
        channel: &str,
        effect: &str,
        outcome: &str,
        dry_run: bool,
        exit_code: Option<i32>,
        summary: &str,
        secrets: Vec<Vec<u8>>,
        now_ms: u64,
    ) -> PyResult<String> {
        if secrets.len() > MAX_SECRETS || summary.len() > MAX_TEXT_BYTES {
            return Err(fail(RemoteError::Invalid("remote.invalid.text")));
        }
        let record = Record {
            host,
            user,
            channel,
            effect: effect_of(effect)?,
            outcome,
            dry_run,
            exit_code,
            summary,
        };
        let refs: Vec<&[u8]> = secrets.iter().map(Vec::as_slice).collect();
        self.inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("remote.poisoned"))?
            .append(&record, &refs, now_ms)
            .map_err(fail)
    }
}

#[pyfunction]
fn remote_classify(command: &str) -> PyResult<String> {
    let effect = classify(command).map_err(fail)?;
    Ok(encode(&effect)?.trim_matches('"').to_owned())
}

#[pyfunction]
fn remote_decide(mode: &str, effect: &str) -> PyResult<String> {
    let decision = decide(Mode::parse(mode).map_err(fail)?, effect_of(effect)?);
    Ok(match decision {
        Decision::Run => "run",
        Decision::NeedConfirm => "need_confirm",
    }
    .to_owned())
}

#[pyfunction]
fn remote_random_key(py: Python<'_>) -> PyResult<Bound<'_, PyBytes>> {
    let mut key = zeroize::Zeroizing::new([0_u8; remote_ops_core::KEY_LEN]);
    getrandom::fill(key.as_mut()).map_err(|_| PyRuntimeError::new_err("remote.random"))?;
    Ok(PyBytes::new(py, key.as_ref()))
}

#[pyfunction]
#[allow(clippy::needless_pass_by_value)]
fn remote_redact(text: &str, secrets: Vec<Vec<u8>>) -> PyResult<String> {
    if text.len() > MAX_TEXT_BYTES || secrets.len() > MAX_SECRETS {
        return Err(fail(RemoteError::Invalid("remote.invalid.text")));
    }
    let refs: Vec<&[u8]> = secrets.iter().map(Vec::as_slice).collect();
    Ok(redact(text, &refs))
}

#[pyfunction]
fn remote_ssh_fingerprint(public_blob: &[u8]) -> String {
    ssh_fingerprint(public_blob)
}

#[pyfunction]
fn remote_tls_fingerprint(der: &[u8]) -> String {
    tls_fingerprint(der)
}

#[pyfunction]
fn remote_normalize_fingerprint(raw: &str) -> PyResult<String> {
    normalize(raw).map_err(fail)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustRemoteVault>()?;
    m.add_class::<RustRemoteLedger>()?;
    m.add_function(wrap_pyfunction!(remote_classify, m)?)?;
    m.add_function(wrap_pyfunction!(remote_decide, m)?)?;
    m.add_function(wrap_pyfunction!(remote_random_key, m)?)?;
    m.add_function(wrap_pyfunction!(remote_redact, m)?)?;
    m.add_function(wrap_pyfunction!(remote_ssh_fingerprint, m)?)?;
    m.add_function(wrap_pyfunction!(remote_tls_fingerprint, m)?)?;
    m.add_function(wrap_pyfunction!(remote_normalize_fingerprint, m)?)?;
    Ok(())
}
