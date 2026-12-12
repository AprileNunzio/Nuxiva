use serde::Deserialize;

use nuxiva_cam_proto::StreamRole;

#[derive(Debug, Clone, Deserialize)]
pub struct PathEntry {
    pub role: StreamRole,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Family {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub banners: Vec<String>,
    pub ports: Vec<u16>,
    pub paths: Vec<PathEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub family: String,
    pub role: StreamRole,
    pub path: String,
    pub port: u16,
}

#[must_use]
pub fn expand(template: &str, channel: u8) -> String {
    template
        .replace("{ch2}", &format!("{channel:02}"))
        .replace("{ch}", &channel.to_string())
}

impl Family {
    #[must_use]
    pub fn matches(&self, text: &str) -> bool {
        let lower = text.to_ascii_lowercase();
        !lower.is_empty()
            && (self
                .aliases
                .iter()
                .chain(self.banners.iter())
                .any(|n| lower.contains(n.as_str()))
                || lower == self.id)
    }

    #[must_use]
    pub fn candidates(&self, channel: u8) -> Vec<Candidate> {
        let mut out = Vec::new();
        for port in &self.ports {
            for entry in &self.paths {
                out.push(Candidate {
                    family: self.id.clone(),
                    role: entry.role,
                    path: expand(&entry.path, channel),
                    port: *port,
                });
            }
        }
        out
    }
}
