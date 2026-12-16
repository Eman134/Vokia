use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::agents::{is_agent_or_replica, Agent};
use crate::session_key::SessionKey;

#[derive(Clone, Debug)]
pub struct ContinuationCancelToken {
    cancelled: Arc<AtomicBool>,
}

impl ContinuationCancelToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cancelled, &other.cancelled)
    }
}

impl Default for ContinuationCancelToken {
    fn default() -> Self {
        Self::new()
    }
}

// Cadeias ativas por sessão: nova mensagem, Parar, pausa de agente/time ou desligar a continuação cancelam na hora.
#[derive(Default)]
pub struct ContinuationRegistry {
    active: Mutex<HashMap<SessionKey, ContinuationCancelToken>>,
}

impl ContinuationRegistry {
    pub fn register(&self, key: &SessionKey) -> ContinuationCancelToken {
        let token = ContinuationCancelToken::new();
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(previous) = active.insert(key.clone(), token.clone()) {
            previous.cancel();
        }
        token
    }

    pub fn unregister(&self, key: &SessionKey, token: &ContinuationCancelToken) {
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        if active.get(key).is_some_and(|current| current.ptr_eq(token)) {
            active.remove(key);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn cancel_session(&self, key: &SessionKey) {
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(token) = active.remove(key) {
            token.cancel();
        }
    }

    pub fn cancel_agent(&self, project_id: i64, agent: &Agent) {
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        let keys: Vec<SessionKey> = active
            .keys()
            .filter(|key| {
                key.project_id == project_id && is_agent_or_replica(key.agent.as_str(), agent)
            })
            .cloned()
            .collect();
        for key in keys {
            if let Some(token) = active.remove(&key) {
                token.cancel();
            }
        }
    }

    pub fn cancel_project(&self, project_id: i64) {
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        let keys: Vec<SessionKey> = active
            .keys()
            .filter(|key| key.project_id == project_id)
            .cloned()
            .collect();
        for key in keys {
            if let Some(token) = active.remove(&key) {
                token.cancel();
            }
        }
    }

    pub fn cancel_all(&self) {
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        for (_, token) in active.drain() {
            token.cancel();
        }
    }
}

pub(in crate::orchestrator) struct ContinuationGuard<'a> {
    registry: &'a ContinuationRegistry,
    key: SessionKey,
    token: ContinuationCancelToken,
}

impl<'a> ContinuationGuard<'a> {
    pub(in crate::orchestrator) fn register(registry: &'a ContinuationRegistry, key: &SessionKey) -> Self {
        let token = registry.register(key);
        Self {
            registry,
            key: key.clone(),
            token,
        }
    }

    pub(in crate::orchestrator) fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }
}

impl Drop for ContinuationGuard<'_> {
    fn drop(&mut self) {
        self.registry.unregister(&self.key, &self.token);
    }
}
