#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub admin: bool,
    pub groups: Vec<String>,
    pub capabilities: Vec<String>,
}

pub trait Directory: core::fmt::Debug + Send + Sync {
    fn identity(&self, user: &str) -> Option<Identity>;
}
