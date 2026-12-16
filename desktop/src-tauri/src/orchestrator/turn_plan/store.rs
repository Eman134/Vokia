use super::model::TurnPlan;
use crate::agents::Agent;
use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::PoisonError;

// ==========================================
// 4. Armazenamento em memória (AppState)
// ==========================================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnPlanSnapshot {
    pub project_id: i64,
    pub agent: Agent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    pub turn_id: String,
    pub plan: TurnPlan,
    pub updated_at: u64,
    pub active: bool,
}

#[derive(Default)]
pub(super) struct TurnPlanStoreInner {
    by_agent: HashMap<(i64, Agent), TurnPlanSnapshot>,
    by_card: HashMap<(i64, String), TurnPlanSnapshot>,
}

#[derive(Default)]
pub struct TurnPlanStore {
    inner: Mutex<TurnPlanStoreInner>,
}

impl TurnPlanStore {
    pub fn upsert(&self, snapshot: TurnPlanSnapshot) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(card_id) = snapshot.card_id.as_ref().filter(|id| !id.trim().is_empty()) {
            inner
                .by_card
                .insert((snapshot.project_id, card_id.clone()), snapshot.clone());
        }
        inner
            .by_agent
            .insert((snapshot.project_id, snapshot.agent.clone()), snapshot);
    }

    pub fn mark_turn_finished(&self, project_id: i64, agent: &Agent, turn_id: &str) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = inner.by_agent.get_mut(&(project_id, agent.clone())) {
            if entry.turn_id == turn_id {
                entry.active = false;
            }
        }
        for entry in inner.by_card.values_mut() {
            if entry.project_id == project_id && &entry.agent == agent && entry.turn_id == turn_id {
                entry.active = false;
            }
        }
    }

    pub fn get(
        &self,
        agent: &Agent,
        project_id: Option<i64>,
        card_id: Option<&str>,
    ) -> Option<TurnPlanSnapshot> {
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let card_id = card_id.map(str::trim).filter(|s| !s.is_empty());

        if let (Some(pid), Some(cid)) = (project_id, card_id) {
            if let Some(snap) = inner.by_agent.get(&(pid, agent.clone())) {
                if snap.card_id.as_deref() == Some(cid) {
                    return Some(snap.clone());
                }
            }
            return inner
                .by_card
                .get(&(pid, cid.to_string()))
                .filter(|snap| &snap.agent == agent)
                .cloned();
        }

        if let Some(pid) = project_id {
            return inner.by_agent.get(&(pid, agent.clone())).cloned();
        }

        if let Some(cid) = card_id {
            let from_agents = inner
                .by_agent
                .values()
                .filter(|snap| &snap.agent == agent && snap.card_id.as_deref() == Some(cid))
                .max_by_key(|snap| (snap.active, snap.updated_at))
                .cloned();
            if from_agents.is_some() {
                return from_agents;
            }
            return inner
                .by_card
                .values()
                .filter(|snap| &snap.agent == agent && snap.card_id.as_deref() == Some(cid))
                .max_by_key(|snap| (snap.active, snap.updated_at))
                .cloned();
        }

        inner
            .by_agent
            .values()
            .filter(|snap| &snap.agent == agent)
            .max_by_key(|snap| (snap.active, snap.updated_at))
            .cloned()
    }

    pub fn forget_project(&self, project_id: i64) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.by_agent.retain(|(pid, _), _| *pid != project_id);
        inner.by_card.retain(|(pid, _), _| *pid != project_id);
    }
}
