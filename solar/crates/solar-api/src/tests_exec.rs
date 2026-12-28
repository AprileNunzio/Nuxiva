use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use solar_domain::SolarResult;
use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_exec::{
    ExecBackend, FakeBackend, Level, Limits, Outcome, ProcessBackend, Spec, Toolchains,
};
use solar_guard::{AuditChain, Interpreter, MemorySink, Shell};
use solar_projects::ProjectStore;
use solar_vault::{StaticKeySource, Vault};

use crate::*;

#[derive(Debug)]
struct Claimed(ProcessBackend);

impl ExecBackend for Claimed {
    fn level(&self) -> Level {
        Level::Contained
    }

    fn run(&self, spec: &Spec) -> SolarResult<Outcome> {
        self.0.run(spec)
    }
}

fn python() -> Option<PathBuf> {
    ["/usr/bin/python3", "/usr/local/bin/python3"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
}

fn api_with(dir: &tempfile::TempDir, backend: Arc<dyn ExecBackend>, timeout_ms: u64) -> Api {
    let clock = Arc::new(FixedClock::new(1_000_000));
    let entropy = Arc::new(CounterEntropy::default());
    let store = ProjectStore::open(dir.path(), clock.clone(), entropy.clone()).expect("store");
    let vault =
        Arc::new(Vault::from_source(&StaticKeySource::new([7; 32]), entropy.clone()).expect("v"));
    let mut toolchains = Toolchains::default();
    let py = python().unwrap_or_else(|| std::env::temp_dir().join("python"));
    toolchains
        .set_interpreter(Interpreter::Python, &py)
        .expect("py");
    toolchains.set_shell(Shell::PowerShell, &py).expect("sh");
    Api::new(
        store,
        vault,
        clock,
        entropy,
        Box::new(MemorySink::default()),
        AuditChain::default(),
        ApiConfig {
            consent_timeout: Duration::from_millis(timeout_ms),
        },
    )
    .with_exec(ExecConfig {
        backend,
        toolchains,
        limits: Limits::default(),
    })
}

fn call(api: &Api, session: &Session, value: &Value) -> Value {
    let bytes = serde_json::to_vec(value).expect("enc");
    serde_json::from_slice(&api.handle(session, &bytes).expect("reply")).expect("dec")
}

fn setup(api: &Api, owner: &Session) -> String {
    let created = call(
        api,
        owner,
        &json!({"jsonrpc":"2.0","id":1,"method":"project.create","params":{"name":"p"}}),
    );
    let project = created["result"]["id"].as_str().expect("id").to_owned();
    call(
        api,
        owner,
        &json!({"jsonrpc":"2.0","id":2,"method":"fs.write","params":{"project":project,"path":"hello.py","text":"print('ciao')\n"}}),
    );
    project
}

#[test]
fn contained_script_runs_without_prompt() {
    let Some(_) = python() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_with(&dir, Arc::new(Claimed(ProcessBackend)), 50);
    let owner = Session::owner();
    let project = setup(&api, &owner);
    let out = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":3,"method":"exec.run","params":{"project":project,"interpreter":"python","file":"hello.py"}}),
    );
    assert_eq!(out["result"]["exit_code"], 0, "{out}");
    assert_eq!(out["result"]["stdout"].as_str().expect("s").trim(), "ciao");
}

#[test]
fn sandbox_mode_refuses_unisolated_backend() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_with(&dir, Arc::new(ProcessBackend), 50);
    let owner = Session::owner();
    let project = setup(&api, &owner);
    let out = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":3,"method":"exec.run","params":{"project":project,"interpreter":"python","file":"hello.py"}}),
    );
    assert_eq!(
        out["error"]["data"]["key"],
        "solar.error.exec.sandbox_unavailable"
    );
}

#[test]
fn script_must_exist_inside_project() {
    let dir = tempfile::tempdir().expect("tmp");
    let fake = Arc::new(FakeBackend::new(Level::Contained, Outcome::default()));
    let api = api_with(&dir, fake.clone(), 50);
    let owner = Session::owner();
    let project = setup(&api, &owner);
    for (file, key) in [
        ("nope.py", "solar.error.exec.script_missing"),
        ("../x.py", "solar.error.path.forbidden"),
    ] {
        let out = call(
            &api,
            &owner,
            &json!({"jsonrpc":"2.0","id":3,"method":"exec.run","params":{"project":project,"interpreter":"python","file":file}}),
        );
        assert_eq!(out["error"]["data"]["key"], key);
    }
    assert!(fake.seen.lock().expect("lock").is_empty());
}

#[test]
fn shell_and_install_need_consent_and_external_cannot_exec_by_default() {
    let dir = tempfile::tempdir().expect("tmp");
    let fake = Arc::new(FakeBackend::new(Level::Contained, Outcome::default()));
    let api = api_with(&dir, fake.clone(), 40);
    let owner = Session::owner();
    let project = setup(&api, &owner);
    let shell = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":3,"method":"exec.shell","params":{"project":project,"shell":"power_shell","line":"Get-Date"}}),
    );
    assert_eq!(shell["error"]["data"]["key"], "solar.error.guard.denied");
    let install = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":4,"method":"exec.install","params":{"project":project,"manager":"pip","name":"requests","version":"2.32.0"}}),
    );
    assert_eq!(install["error"]["data"]["key"], "solar.error.guard.denied");
    let external = Session::external(&[SessionScope::Read, SessionScope::Write]);
    let blocked = call(
        &api,
        &external,
        &json!({"jsonrpc":"2.0","id":5,"method":"exec.run","params":{"project":project,"interpreter":"python","file":"hello.py"}}),
    );
    assert_eq!(blocked["error"]["data"]["key"], "solar.error.api.scope");
    assert!(fake.seen.lock().expect("lock").is_empty());
}

#[test]
fn exec_unavailable_without_backend_config() {
    let dir = tempfile::tempdir().expect("tmp");
    let clock = Arc::new(FixedClock::new(1));
    let entropy = Arc::new(CounterEntropy::default());
    let store = ProjectStore::open(dir.path(), clock.clone(), entropy.clone()).expect("store");
    let vault =
        Arc::new(Vault::from_source(&StaticKeySource::new([8; 32]), entropy.clone()).expect("v"));
    let api = Api::new(
        store,
        vault,
        clock,
        entropy,
        Box::new(MemorySink::default()),
        AuditChain::default(),
        ApiConfig::default(),
    );
    let owner = Session::owner();
    let project = setup(&api, &owner);
    let out = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":3,"method":"exec.run","params":{"project":project,"interpreter":"python","file":"hello.py"}}),
    );
    assert_eq!(out["error"]["data"]["key"], "solar.error.exec.unavailable");
}

#[test]
fn bridge_catalog_plan_and_guarded_run() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_with(
        &dir,
        Arc::new(FakeBackend::new(Level::Contained, Outcome::default())),
        30,
    );
    let owner = Session::owner();
    let project = setup(&api, &owner);
    let catalog = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":3,"method":"bridge.catalog","params":{"project":project}}),
    );
    assert_eq!(catalog["result"]["status"], "success");
    let request =
        json!({"app":"blender","project":{"grant":"project","path":"scena"},"op":{"op":"probe"}});
    let planned = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":4,"method":"bridge.plan","params":{"project":project,"request":request}}),
    );
    assert!(
        planned.get("error").is_none()
            || planned["error"]["data"]["key"] == "solar.error.bridge.rejected"
    );
    let run = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":5,"method":"bridge.run","params":{"project":project,"request":request}}),
    );
    assert_eq!(run["error"]["data"]["key"], "solar.error.guard.denied");
    let external = Session::external(&[SessionScope::Read, SessionScope::Write]);
    let blocked = call(
        &api,
        &external,
        &json!({"jsonrpc":"2.0","id":6,"method":"bridge.run","params":{"project":project,"request":request}}),
    );
    assert_eq!(blocked["error"]["data"]["key"], "solar.error.api.scope");
}
