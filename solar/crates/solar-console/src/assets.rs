#[derive(Debug, Clone, Copy)]
pub struct Asset {
    pub content_type: &'static str,
    pub body: &'static str,
}

pub trait AssetSource: core::fmt::Debug + Send + Sync {
    fn asset(&self, path: &str) -> Option<Asset>;
}

pub trait WidgetSource: core::fmt::Debug + Send + Sync {
    fn widgets_json(&self, now_ms: u64) -> String;
    fn data_json(&self, now_ms: u64) -> String;
}
