use serde_json::{Value, json};
use solar_api::{Api, Session};
use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLine {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    pub mine: bool,
    pub text: String,
}

#[derive(Clone)]
pub(crate) struct ModelHandle(pub(crate) std::sync::Arc<dyn solar_agents::ModelClient>);

impl core::fmt::Debug for ModelHandle {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("ModelHandle")
    }
}

#[derive(Debug)]
pub struct Controller {
    api: Api,
    session: Session,
    next_id: u64,
    damaged: usize,
    pub(crate) model: Option<ModelHandle>,
    pub(crate) audit: Option<(std::path::PathBuf, std::sync::Arc<solar_vault::Vault>)>,
}

pub(crate) fn text_of(value: &Value, pointer: &str) -> SolarResult<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(SolarError::invalid("solar.error.shell.reply"))
}

impl Controller {
    #[must_use]
    pub fn new(api: Api) -> Self {
        Self {
            api,
            session: Session::owner(),
            next_id: 1,
            damaged: 0,
            audit: None,
            model: None,
        }
    }

    #[must_use]
    pub fn with_model(mut self, model: std::sync::Arc<dyn solar_agents::ModelClient>) -> Self {
        self.model = Some(ModelHandle(model));
        self
    }

    #[must_use]
    pub fn with_audit(
        mut self,
        path: std::path::PathBuf,
        vault: std::sync::Arc<solar_vault::Vault>,
    ) -> Self {
        self.audit = Some((path, vault));
        self
    }

    pub(crate) fn call(&mut self, method: &str, params: &Value) -> SolarResult<Value> {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let bytes = serde_json::to_vec(&request).map_err(|e| {
            SolarError::invalid("solar.error.shell.encode").with_detail(e.to_string())
        })?;
        let reply = self
            .api
            .handle(&self.session, &bytes)
            .ok_or(SolarError::invalid("solar.error.shell.reply"))?;
        let value: Value = serde_json::from_slice(&reply).map_err(|e| {
            SolarError::invalid("solar.error.shell.decode").with_detail(e.to_string())
        })?;
        if let Some(error) = value.get("error") {
            let key = error
                .pointer("/data/key")
                .and_then(Value::as_str)
                .unwrap_or("solar.error.shell.unknown")
                .to_owned();
            return Err(SolarError::invalid("solar.error.shell.remote").with_detail(key));
        }
        value
            .get("result")
            .cloned()
            .ok_or(SolarError::invalid("solar.error.shell.reply"))
    }

    pub fn projects(&mut self) -> SolarResult<Vec<ProjectLine>> {
        let result = self.call("project.list", &json!({}))?;
        let items = result
            .get("projects")
            .and_then(Value::as_array)
            .ok_or(SolarError::invalid("solar.error.shell.reply"))?;
        items
            .iter()
            .map(|p| {
                Ok(ProjectLine {
                    id: text_of(p, "/id")?,
                    name: text_of(p, "/name")?,
                })
            })
            .collect()
    }

    pub fn create_project(&mut self, name: &str) -> SolarResult<ProjectLine> {
        let result = self.call("project.create", &json!({"name": name}))?;
        Ok(ProjectLine {
            id: text_of(&result, "/id")?,
            name: text_of(&result, "/name")?,
        })
    }

    #[must_use]
    pub const fn damaged(&self) -> usize {
        self.damaged
    }

    pub(crate) fn conversation(&mut self, project: &str) -> SolarResult<String> {
        let list = self.call("chat.list", &json!({"project": project}))?;
        self.damaged = list
            .get("damaged")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if let Some(first) = list
            .get("conversations")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
        {
            return text_of(first, "/id");
        }
        let created = self.call("chat.create", &json!({"project": project, "title": "main"}))?;
        text_of(&created, "/id")
    }

    pub fn history(&mut self, project: &str) -> SolarResult<Vec<ChatLine>> {
        let conversation = self.conversation(project)?;
        let loaded = self.call(
            "chat.load",
            &json!({"project": project, "conversation": conversation}),
        )?;
        let items = loaded
            .get("messages")
            .and_then(Value::as_array)
            .ok_or(SolarError::invalid("solar.error.shell.reply"))?;
        items
            .iter()
            .map(|m| {
                Ok(ChatLine {
                    mine: text_of(m, "/role")? == "user",
                    text: text_of(m, "/text")?,
                })
            })
            .collect()
    }

    pub fn send(&mut self, project: &str, text: &str) -> SolarResult<ChatLine> {
        let conversation = self.conversation(project)?;
        let sent = self.call(
            "chat.send",
            &json!({"project": project, "conversation": conversation, "text": text}),
        )?;
        Ok(ChatLine {
            mine: text_of(&sent, "/role")? == "user",
            text: text_of(&sent, "/text")?,
        })
    }
}
