#[derive(Debug, Clone, Copy)]
pub struct Asset {
    pub content_type: &'static str,
    pub body: &'static str,
}

#[derive(Debug, Clone)]
pub struct BytesAsset {
    pub content_type: &'static str,
    pub body: Vec<u8>,
    pub immutable: bool,
}

pub trait AssetSource: core::fmt::Debug + Send + Sync {
    fn asset(&self, path: &str) -> Option<Asset>;

    fn bytes_asset(&self, _path: &str) -> solar_domain::SolarResult<Option<BytesAsset>> {
        Ok(None)
    }
}

pub trait WidgetSource: core::fmt::Debug + Send + Sync {
    fn widgets_json(&self, now_ms: u64) -> String;
    fn data_json(&self, now_ms: u64) -> String;
}
