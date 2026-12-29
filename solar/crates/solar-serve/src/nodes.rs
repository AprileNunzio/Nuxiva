use solar_console::NodeSource;

#[derive(Debug)]
pub struct LocalNode {
    pub id: String,
}

impl LocalNode {
    #[must_use]
    pub fn detect() -> Self {
        let id = std::env::var("HOSTNAME")
            .or_else(|_| std::env::var("COMPUTERNAME"))
            .unwrap_or_else(|_| "local".to_owned());
        Self { id }
    }
}

impl NodeSource for LocalNode {
    fn nodes_json(&self) -> String {
        serde_json::json!({
            "nodes": [{
                "id": self.id,
                "state": "online",
                "os": std::env::consts::OS,
                "version": env!("CARGO_PKG_VERSION"),
            }]
        })
        .to_string()
    }
}
