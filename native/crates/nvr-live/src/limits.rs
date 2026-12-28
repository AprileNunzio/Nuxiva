use std::collections::BTreeMap;

use nuxiva_nvr_core::valid_id;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitError {
    InvalidCamera,
    TooManyViewers,
    BandwidthExceeded,
}

#[derive(Debug, Clone)]
pub struct ViewerLimiter {
    max_total: usize,
    max_per_camera: usize,
    max_kbps: u64,
    per_camera: BTreeMap<String, usize>,
    total: usize,
    kbps: u64,
}

impl ViewerLimiter {
    #[must_use]
    pub fn new(max_total: usize, max_per_camera: usize, max_kbps: u64) -> Self {
        Self {
            max_total,
            max_per_camera,
            max_kbps,
            per_camera: BTreeMap::new(),
            total: 0,
            kbps: 0,
        }
    }

    pub fn acquire(&mut self, camera: &str, kbps: u64) -> Result<(), LimitError> {
        if !valid_id(camera) {
            return Err(LimitError::InvalidCamera);
        }
        let count = self.per_camera.get(camera).copied().unwrap_or(0);
        if self.total >= self.max_total || count >= self.max_per_camera {
            return Err(LimitError::TooManyViewers);
        }
        if self.kbps.saturating_add(kbps) > self.max_kbps {
            return Err(LimitError::BandwidthExceeded);
        }
        self.per_camera
            .insert(camera.to_owned(), count.saturating_add(1));
        self.total = self.total.saturating_add(1);
        self.kbps = self.kbps.saturating_add(kbps);
        Ok(())
    }

    pub fn release(&mut self, camera: &str, kbps: u64) {
        if let Some(count) = self.per_camera.get_mut(camera) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.per_camera.remove(camera);
            }
            self.total = self.total.saturating_sub(1);
            self.kbps = self.kbps.saturating_sub(kbps);
        }
    }
}
