use serde_json::{Value, json};

#[derive(Debug)]
pub struct Tool {
    pub name: &'static str,
    pub method: &'static str,
    pub description: &'static str,
    pub required: &'static [&'static str],
    pub properties: &'static [(&'static str, &'static str)],
}

pub const TOOLS: [Tool; 8] = [
    Tool {
        name: "solar_project_list",
        method: "project.list",
        description: "List Solar projects",
        required: &[],
        properties: &[],
    },
    Tool {
        name: "solar_project_create",
        method: "project.create",
        description: "Create an isolated Solar project",
        required: &["name"],
        properties: &[("name", "string")],
    },
    Tool {
        name: "solar_fs_list",
        method: "fs.list",
        description: "List files of a project directory",
        required: &["project"],
        properties: &[("project", "string"), ("path", "string")],
    },
    Tool {
        name: "solar_fs_read",
        method: "fs.read",
        description: "Read a UTF-8 text file from a project",
        required: &["project", "path"],
        properties: &[("project", "string"), ("path", "string")],
    },
    Tool {
        name: "solar_fs_write",
        method: "fs.write",
        description: "Write a UTF-8 text file in a project",
        required: &["project", "path", "text"],
        properties: &[
            ("project", "string"),
            ("path", "string"),
            ("text", "string"),
        ],
    },
    Tool {
        name: "solar_chat_list",
        method: "chat.list",
        description: "List conversations of a project",
        required: &["project"],
        properties: &[("project", "string")],
    },
    Tool {
        name: "solar_chat_load",
        method: "chat.load",
        description: "Load messages of a conversation",
        required: &["project", "conversation"],
        properties: &[("project", "string"), ("conversation", "string")],
    },
    Tool {
        name: "solar_chat_send",
        method: "chat.send",
        description: "Append a user message to a conversation",
        required: &["project", "conversation", "text"],
        properties: &[
            ("project", "string"),
            ("conversation", "string"),
            ("text", "string"),
        ],
    },
];

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

pub fn listing() -> Value {
    let tools: Vec<Value> = TOOLS
        .iter()
        .map(|t| {
            let properties: serde_json::Map<String, Value> = t
                .properties
                .iter()
                .map(|(k, ty)| ((*k).to_owned(), json!({"type": ty})))
                .collect();
            json!({
                "name": t.name,
                "description": t.description,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": t.required,
                    "additionalProperties": false
                }
            })
        })
        .collect();
    json!({"tools": tools})
}
