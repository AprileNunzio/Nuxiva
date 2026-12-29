use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};

use solar_domain::{SolarError, SolarResult};

use crate::event::{Event, Topic};

const MAX_SUBSCRIBERS: usize = 256;
const QUEUE_DEPTH: usize = 256;

struct Slot {
    prefix: String,
    sender: SyncSender<Event>,
}

#[derive(Debug)]
pub struct Subscription {
    receiver: Receiver<Event>,
}

impl Subscription {
    #[must_use]
    pub fn try_next(&self) -> Option<Event> {
        self.receiver.try_recv().ok()
    }
}

#[derive(Clone)]
pub struct EventBus {
    slots: Arc<Mutex<Vec<Slot>>>,
}

impl core::fmt::Debug for EventBus {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("EventBus").finish_non_exhaustive()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn lock(&self) -> SolarResult<MutexGuard<'_, Vec<Slot>>> {
        self.slots
            .lock()
            .map_err(|_| SolarError::integrity("solar.error.event.bus_poisoned"))
    }

    pub fn subscribe(&self, prefix: &str) -> SolarResult<Subscription> {
        if prefix.is_empty() || prefix.len() > 64 {
            return Err(SolarError::invalid("solar.error.event.prefix"));
        }
        Topic::parse(&format!("{prefix}.x"))?;
        let mut slots = self.lock()?;
        if slots.len() >= MAX_SUBSCRIBERS {
            return Err(SolarError::limit("solar.error.event.subscribers"));
        }
        let (sender, receiver) = sync_channel(QUEUE_DEPTH);
        slots.push(Slot {
            prefix: prefix.to_owned(),
            sender,
        });
        Ok(Subscription { receiver })
    }

    pub fn publish(&self, event: &Event) -> SolarResult<usize> {
        let mut delivered = 0usize;
        let mut slots = self.lock()?;
        slots.retain(|slot| {
            let topic = event.topic().as_str();
            let matches = topic == slot.prefix
                || topic
                    .strip_prefix(slot.prefix.as_str())
                    .is_some_and(|rest| rest.starts_with('.'));
            if !matches {
                return true;
            }
            match slot.sender.try_send(event.clone()) {
                Ok(()) => {
                    delivered = delivered.saturating_add(1);
                    true
                }
                Err(TrySendError::Full(_)) => true,
                Err(TrySendError::Disconnected(_)) => false,
            }
        });
        Ok(delivered)
    }
}
