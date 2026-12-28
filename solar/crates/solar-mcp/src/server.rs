use std::io::{BufRead, Read, Write};
use std::sync::Arc;

use serde_json::{Value, json};
use solar_api::{Api, Session};
use solar_domain::{SolarError, SolarResult};

use crate::tools::{find, listing};

pub const PROTOCOL_VERSION: &str = "2025-06-18";
pub const MAX_LINE: usize = 1 << 20;

#[derive(Debug)]
pub struct McpServer {
    api: Arc<Api>,
    session: Session,
}

fn reply(id: &Value, result: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn fault(id: &Value, code: i64, key: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": key}})
}

impl McpServer {
    #[must_use]
    pub fn new(api: Arc<Api>, session: Session) -> Self {
        Self { api, session }
    }

    fn call(&self, params: &Value) -> Result<Value, (i64, &'static str)> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or((-32602, "solar.error.mcp.params"))?;
        let tool = find(name).ok_or((-32602, "solar.error.mcp.unknown_tool"))?;
        let arguments = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !arguments.is_object() {
            return Err((-32602, "solar.error.mcp.params"));
        }
        let request =
            json!({"jsonrpc": "2.0", "id": 1, "method": tool.method, "params": arguments});
        let bytes =
            serde_json::to_vec(&request).map_err(|_| (-32603, "solar.error.mcp.internal"))?;
        let raw = self
            .api
            .handle(&self.session, &bytes)
            .ok_or((-32603, "solar.error.mcp.internal"))?;
        let value: Value =
            serde_json::from_slice(&raw).map_err(|_| (-32603, "solar.error.mcp.internal"))?;
        let (text, is_error) = match value.get("result") {
            Some(result) => (result.to_string(), false),
            None => (
                value
                    .pointer("/error/data/key")
                    .and_then(Value::as_str)
                    .unwrap_or("solar.error.mcp.internal")
                    .to_owned(),
                true,
            ),
        };
        Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
    }

    pub fn handle_line(&self, line: &str) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => {
                return Some(fault(&Value::Null, -32700, "solar.error.mcp.parse").to_string());
            }
        };
        let id = message.get("id").cloned();
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let id = id?;
        if !matches!(id, Value::Number(_) | Value::String(_)) {
            return Some(fault(&Value::Null, -32600, "solar.error.mcp.request").to_string());
        }
        let out = match method {
            "initialize" => reply(
                &id,
                &json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "nuxiva-solar", "version": solar_api::API_VERSION}
                }),
            ),
            "ping" => reply(&id, &json!({})),
            "tools/list" => reply(&id, &listing()),
            "tools/call" => match self.call(&params) {
                Ok(result) => reply(&id, &result),
                Err((code, key)) => fault(&id, code, key),
            },
            _ => fault(&id, -32601, "solar.error.mcp.method"),
        };
        Some(out.to_string())
    }
}

fn read_line<R: BufRead>(reader: &mut R, buf: &mut Vec<u8>) -> SolarResult<bool> {
    buf.clear();
    let limit = u64::try_from(MAX_LINE)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let read = reader
        .by_ref()
        .take(limit)
        .read_until(b'\n', buf)
        .map_err(|e| SolarError::io("solar.error.mcp.read", &e))?;
    if read == 0 {
        return Ok(false);
    }
    if buf.len() > MAX_LINE {
        return Err(SolarError::limit("solar.error.mcp.too_large"));
    }
    Ok(true)
}

pub fn serve_lines<R: BufRead, W: Write>(
    server: &McpServer,
    reader: &mut R,
    writer: &mut W,
) -> SolarResult<()> {
    let mut buf = Vec::new();
    while read_line(reader, &mut buf)? {
        let text = String::from_utf8_lossy(&buf);
        let line = text.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(out) = server.handle_line(line) {
            writer
                .write_all(out.as_bytes())
                .and_then(|()| writer.write_all(b"\n"))
                .and_then(|()| writer.flush())
                .map_err(|e| SolarError::io("solar.error.mcp.write", &e))?;
        }
    }
    Ok(())
}
