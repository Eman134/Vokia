use std::time::Instant;

use crate::agents::Agent;
use crate::state::{AppState, WaitingReason};

use super::super::error::FlowError;

pub(crate) struct ActiveInstance {
    pub(crate) project_id: i64,
    pub(crate) agent: Agent,
    pub(crate) item_id: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueuedJobMetric {
    pub(crate) project_id: i64,
    pub(crate) agent: String,
    pub(crate) item_id: Option<String>,
    pub(crate) wait_ms: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WaitingDelegationMetric {
    pub(crate) project_id: i64,
    pub(crate) agent: String,
    pub(crate) item_id: Option<String>,
    pub(crate) wait_ms: u64,
    pub(crate) reason: WaitingReason,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueMetricsSnapshot {
    pub(crate) active_instances: usize,
    pub(crate) total_queued: usize,
    pub(crate) total_waiting: usize,
    pub(crate) queued_jobs: Vec<QueuedJobMetric>,
    pub(crate) waiting_delegations: Vec<WaitingDelegationMetric>,
}

// Fluxos em andamento em todos os projetos; réplicas são as que têm sufixo -<n> no id.
pub(crate) fn all_active_instances(state: &AppState) -> Result<Vec<ActiveInstance>, FlowError> {
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    Ok(flow
        .pending
        .keys()
        .map(|key| ActiveInstance {
            project_id: key.project_id,
            agent: key.agent.clone(),
            item_id: flow.running.get(key).cloned(),
        })
        .collect())
}

pub(crate) fn active_instances(
    state: &AppState,
    project_id: i64,
) -> Result<Vec<ActiveInstance>, FlowError> {
    Ok(all_active_instances(state)?
        .into_iter()
        .filter(|instance| instance.project_id == project_id)
        .collect())
}

pub(crate) fn has_flow(state: &AppState, project_id: Option<i64>) -> Result<bool, FlowError> {
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    Ok(flow
        .pending
        .keys()
        .any(|key| project_id.is_none_or(|id| key.project_id == id)))
}

pub(crate) fn queue_metrics(state: &AppState) -> Result<QueueMetricsSnapshot, FlowError> {
    let now = Instant::now();
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let queued_jobs: Vec<QueuedJobMetric> = flow
        .pending
        .iter()
        .flat_map(|(key, deque)| {
            deque.iter().map(move |job| QueuedJobMetric {
                project_id: key.project_id,
                agent: key.agent.to_string(),
                item_id: job.context.item_id.clone(),
                wait_ms: now.saturating_duration_since(job.queued_at).as_millis() as u64,
            })
        })
        .collect();
    let waiting_delegations: Vec<WaitingDelegationMetric> = flow
        .waiting
        .iter()
        .flat_map(|(&project_id, deque)| {
            deque.iter().map(move |waiting| WaitingDelegationMetric {
                project_id,
                agent: waiting.base.to_string(),
                item_id: waiting.context.item_id.clone(),
                wait_ms: now.saturating_duration_since(waiting.queued_at).as_millis() as u64,
                reason: waiting.reason,
            })
        })
        .collect();
    Ok(QueueMetricsSnapshot {
        active_instances: flow.pending.len(),
        total_queued: queued_jobs.len(),
        total_waiting: waiting_delegations.len(),
        queued_jobs,
        waiting_delegations,
    })
}
