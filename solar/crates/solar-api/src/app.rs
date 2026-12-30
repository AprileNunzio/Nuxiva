use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::Value;
use solar_chat::ConversationStore;
use solar_domain::{Clock, Entropy, ProjectId, SolarError, SolarResult};
use solar_guard::{AuditChain, AuditSink, Authorization, Capability, Context, Guard};
use solar_projects::ProjectStore;
use solar_vault::Vault;

use crate::broker::Broker;
use crate::methods;
use crate::rpc::{self, MAX_FRAME, Request};
use crate::session::{Session, Sessions};

pub const API_VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy)]
pub struct ApiConfig {
    pub consent_timeout: Duration,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            consent_timeout: Duration::from_secs(60),
        }
    }
}

pub struct Api {
    pub(crate) store: ProjectStore,
    vault: Arc<Vault>,
    pub(crate) clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
    guard: Mutex<Guard>,
    pub(crate) broker: Arc<Broker>,
    sessions: Mutex<Sessions>,
    direct: Mutex<HashMap<ProjectId, u64>>,
    pub(crate) exec: Option<crate::execution::ExecConfig>,
    pub(crate) jobs: Option<Arc<Mutex<solar_jobs::Engine>>>,
    pub(crate) bridge_apps: std::collections::BTreeMap<String, std::path::PathBuf>,
}

impl core::fmt::Debug for Api {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Api")
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Api {
    #[must_use]
    pub fn new(
        store: ProjectStore,
        vault: Arc<Vault>,
        clock: Arc<dyn Clock>,
        entropy: Arc<dyn Entropy>,
        sink: Box<dyn AuditSink>,
        chain: AuditChain,
        config: ApiConfig,
    ) -> Self {
        let broker = Arc::new(Broker::new(config.consent_timeout));
        let guard = Guard::new(Arc::clone(&clock), broker.clone(), sink, chain);
        Self {
            store,
            vault,
            clock,
            entropy,
            guard: Mutex::new(guard),
            broker,
            sessions: Mutex::new(Sessions::default()),
            direct: Mutex::new(HashMap::new()),
            exec: None,
            jobs: None,
            bridge_apps: std::collections::BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn with_bridge_apps(
        mut self,
        apps: std::collections::BTreeMap<String, std::path::PathBuf>,
    ) -> Self {
        self.bridge_apps = apps;
        self
    }

    #[must_use]
    pub fn with_jobs(mut self, engine: Arc<Mutex<solar_jobs::Engine>>) -> Self {
        self.jobs = Some(engine);
        self
    }

    #[must_use]
    pub fn with_exec(mut self, exec: crate::execution::ExecConfig) -> Self {
        self.exec = Some(exec);
        self
    }

    pub fn issue_token(&self, session: Session) -> SolarResult<String> {
        lock(&self.sessions).issue(self.entropy.as_ref(), session)
    }

    pub fn revoke_token(&self, token: &str) -> bool {
        lock(&self.sessions).revoke(token)
    }

    pub(crate) fn chats(&self, project: ProjectId) -> SolarResult<ConversationStore> {
        Ok(ConversationStore::new(
            self.store.chats_dir(project)?,
            project,
            Arc::clone(&self.vault),
            Arc::clone(&self.clock),
            Arc::clone(&self.entropy),
        ))
    }

    pub(crate) fn set_direct(&self, project: ProjectId, until_ms: Option<u64>) {
        let mut map = lock(&self.direct);
        match until_ms {
            Some(until) => {
                map.insert(project, until);
            }
            None => {
                map.remove(&project);
            }
        }
    }

    fn context(&self, session: &Session, project: ProjectId) -> SolarResult<Context> {
        let record = self.store.get(project)?;
        Ok(Context {
            project,
            mode: record.mode,
            direct_until_ms: lock(&self.direct).get(&project).copied(),
            actor: session.actor,
        })
    }

    pub(crate) fn authorize(
        &self,
        session: &Session,
        project: ProjectId,
        capability: &Capability,
    ) -> SolarResult<Authorization> {
        let ctx = self.context(session, project)?;
        lock(&self.guard).authorize(&ctx, capability)
    }

    pub(crate) fn report(
        &self,
        session: &Session,
        project: ProjectId,
        capability: &Capability,
        ok: bool,
    ) -> SolarResult<()> {
        let ctx = self.context(session, project)?;
        lock(&self.guard).report(&ctx, capability, ok)
    }

    pub fn handle_with_token(&self, token: &str, bytes: &[u8]) -> Option<Vec<u8>> {
        let session = lock(&self.sessions).lookup(token);
        match session {
            Some(s) => self.handle(&s, bytes),
            None => Some(encode(&rpc::failure(
                &Value::Null,
                -32001,
                "solar.error.api.unauthenticated",
            ))),
        }
    }

    pub fn handle(&self, session: &Session, bytes: &[u8]) -> Option<Vec<u8>> {
        if bytes.len() > MAX_FRAME || !rpc::depth_ok(bytes) {
            return Some(encode(&rpc::failure(
                &Value::Null,
                -32600,
                "solar.error.api.too_large",
            )));
        }
        let request: Request = match serde_json::from_slice(bytes) {
            Ok(r) => r,
            Err(_) => {
                return Some(encode(&rpc::failure(
                    &Value::Null,
                    -32700,
                    "solar.error.api.parse",
                )));
            }
        };
        let id = request.id.clone().unwrap_or(Value::Null);
        if request.jsonrpc != "2.0" || !rpc::valid_id(&id) {
            return Some(encode(&rpc::failure(
                &Value::Null,
                -32600,
                "solar.error.api.request",
            )));
        }
        let outcome = methods::dispatch(self, session, &request.method, request.params);
        request.id.as_ref()?;
        let value = match outcome {
            Ok(result) => rpc::success(&id, &result),
            Err(error) => rpc::failure_from(&id, &error),
        };
        Some(encode(&value))
    }
}

fn encode(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_else(|_| b"{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{\"code\":-32603,\"message\":\"solar.error.api.internal\"}}".to_vec())
}

pub(crate) fn unauthorized() -> SolarError {
    SolarError::denied("solar.error.api.scope")
}
