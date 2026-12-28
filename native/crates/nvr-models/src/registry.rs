use std::collections::BTreeMap;

use nuxiva_nvr_calibrate::ModelClass;

use crate::card::{ModelCard, ModelError};

#[derive(Debug, Clone, Default)]
pub struct Registry {
    cards: BTreeMap<(String, String), ModelCard>,
}

impl Registry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, card: ModelCard) -> Result<(), ModelError> {
        card.validate()?;
        let key = (card.name.clone(), card.version.clone());
        if self.cards.contains_key(&key) {
            return Err(ModelError::Duplicate);
        }
        self.cards.insert(key, card);
        Ok(())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    #[must_use]
    pub fn best_for(&self, wanted: ModelClass) -> Option<&ModelCard> {
        self.cards
            .values()
            .filter(|c| c.class <= wanted)
            .max_by(|a, b| (a.class, &a.version).cmp(&(b.class, &b.version)))
    }
}
