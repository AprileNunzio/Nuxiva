use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use solar_domain::{SolarError, SolarResult};
use solar_guard::{Answer, Capability, ConsentPrompt, ConsentRequest, Risk, Scope};

#[derive(Debug)]
struct Pending {
    id: u64,
    request: ConsentRequest,
    answer: Option<Answer>,
}

#[derive(Debug, Default)]
struct State {
    next: u64,
    items: Vec<Pending>,
}

#[derive(Debug)]
pub struct Broker {
    state: Mutex<State>,
    changed: Condvar,
    timeout: Duration,
}

#[derive(Debug, Serialize)]
pub struct PendingView {
    pub id: u64,
    pub project: String,
    pub capability: Capability,
    pub risk: Risk,
    pub scopes: Vec<Scope>,
    pub confirm_delay_ms: u64,
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Broker {
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            timeout,
        }
    }

    #[must_use]
    pub fn pending(&self) -> Vec<PendingView> {
        lock(&self.state)
            .items
            .iter()
            .filter(|p| p.answer.is_none())
            .map(|p| PendingView {
                id: p.id,
                project: p.request.project.to_string(),
                capability: p.request.capability.clone(),
                risk: p.request.risk,
                scopes: p.request.allowed_scopes.clone(),
                confirm_delay_ms: p.request.confirm_delay_ms,
            })
            .collect()
    }

    pub fn answer(&self, id: u64, answer: Answer) -> SolarResult<()> {
        let mut state = lock(&self.state);
        let item = state
            .items
            .iter_mut()
            .find(|p| p.id == id && p.answer.is_none())
            .ok_or(SolarError::not_found("solar.error.consent.not_found"))?;
        item.answer = Some(answer);
        drop(state);
        self.changed.notify_all();
        Ok(())
    }
}

impl ConsentPrompt for Broker {
    fn ask(&self, request: &ConsentRequest) -> SolarResult<Answer> {
        let mut state = lock(&self.state);
        let id = state.next;
        state.next = state.next.saturating_add(1);
        state.items.push(Pending {
            id,
            request: request.clone(),
            answer: None,
        });
        let (mut state, _) = self
            .changed
            .wait_timeout_while(state, self.timeout, |s| {
                s.items.iter().any(|p| p.id == id && p.answer.is_none())
            })
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let position = state.items.iter().position(|p| p.id == id);
        let answer = position
            .map(|i| state.items.remove(i))
            .and_then(|p| p.answer);
        Ok(answer.unwrap_or(Answer::Deny))
    }
}
