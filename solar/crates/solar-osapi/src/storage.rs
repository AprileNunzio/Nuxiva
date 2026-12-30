use std::collections::BTreeMap;

use solar_domain::SolarResult;

pub trait ProfileStorage: core::fmt::Debug + Send + Sync {
    fn load(&self, user: &str) -> SolarResult<Option<Vec<u8>>>;
    fn save(&mut self, user: &str, bytes: Vec<u8>) -> SolarResult<()>;
}

#[derive(Debug, Default)]
pub struct MemoryProfiles {
    items: BTreeMap<String, Vec<u8>>,
}

impl ProfileStorage for MemoryProfiles {
    fn load(&self, user: &str) -> SolarResult<Option<Vec<u8>>> {
        Ok(self.items.get(user).cloned())
    }

    fn save(&mut self, user: &str, bytes: Vec<u8>) -> SolarResult<()> {
        self.items.insert(user.to_owned(), bytes);
        Ok(())
    }
}
