use tauri::AppHandle;

use crate::agents::Agent;
use crate::events::VokiaEvent;
use crate::orchestrator::emit::emit;
use crate::orchestrator::error::{FlowError, RequestOutcome};
use crate::state::{AppState, DeferredSettlement};

use super::branches::{has_open_batch_for_card, has_open_branch_for_card};

pub(in crate::orchestrator) fn worst_outcome(
    a: RequestOutcome,
    b: RequestOutcome,
) -> RequestOutcome {
    let rank = |outcome: RequestOutcome| match outcome {
        RequestOutcome::Failed => 2,
        RequestOutcome::Paused => 1,
        _ => 0,
    };
    if rank(b) > rank(a) {
        b
    } else {
        a
    }
}

pub(in crate::orchestrator) fn upsert_deferred(
    list: &mut Vec<DeferredSettlement>,
    entry: DeferredSettlement,
) {
    if let Some(existing) = list.iter_mut().find(|item| item.run_id == entry.run_id) {
        existing.outcome = worst_outcome(existing.outcome, entry.outcome);
    } else {
        list.push(entry);
    }
}

pub(in crate::orchestrator) fn emit_settlements(
    app: &AppHandle,
    settlements: Vec<DeferredSettlement>,
) -> Result<(), FlowError> {
    for settlement in settlements {
        emit(
            app,
            VokiaEvent::RequestSettled {
                run_id: settlement.run_id,
                project_id: settlement.project_id,
                outcome: settlement.outcome,
            },
        )?;
    }
    Ok(())
}

// Emite RequestSettled imediatamente apenas quando não há ramos nem lotes abertos para o card/lote;
// caso contrário, adia e acumula o pior desfecho até o último ramo/lote fechar.
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn settle_or_defer_runs(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
    batch: Option<u64>,
    run_ids: &[u64],
    outcome: RequestOutcome,
) -> Result<(), FlowError> {
    if run_ids.is_empty() {
        return Ok(());
    }
    let emit_now = {
        let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        if let Some(item) = item_id {
            if has_open_branch_for_card(&flow, project_id, item)
                || has_open_batch_for_card(&flow, project_id, item)
            {
                let entries = flow
                    .deferred_card_settlements
                    .entry((project_id, item.to_string()))
                    .or_default();
                for &run_id in run_ids {
                    upsert_deferred(
                        entries,
                        DeferredSettlement {
                            run_id,
                            project_id,
                            outcome,
                        },
                    );
                }
                Vec::new()
            } else {
                run_ids
                    .iter()
                    .map(|&run_id| DeferredSettlement {
                        run_id,
                        project_id,
                        outcome,
                    })
                    .collect()
            }
        } else {
            let open_batch = batch
                .filter(|id| flow.batches.contains_key(id))
                .map(|id| (id, flow.batches.get(&id).and_then(|b| b.item_id.clone())))
                .or_else(|| {
                    flow.batches
                        .iter()
                        .find(|(_, b)| b.project_id == project_id && &b.leader == agent)
                        .map(|(id, b)| (*id, b.item_id.clone()))
                });
            match open_batch {
                Some((_, Some(card_item))) => {
                    let entries = flow
                        .deferred_card_settlements
                        .entry((project_id, card_item))
                        .or_default();
                    for &run_id in run_ids {
                        upsert_deferred(
                            entries,
                            DeferredSettlement {
                                run_id,
                                project_id,
                                outcome,
                            },
                        );
                    }
                    Vec::new()
                }
                Some((batch_id, None)) => {
                    let entries = flow
                        .deferred_batch_settlements
                        .entry(batch_id)
                        .or_default();
                    for &run_id in run_ids {
                        upsert_deferred(
                            entries,
                            DeferredSettlement {
                                run_id,
                                project_id,
                                outcome,
                            },
                        );
                    }
                    Vec::new()
                }
                None => run_ids
                    .iter()
                    .map(|&run_id| DeferredSettlement {
                        run_id,
                        project_id,
                        outcome,
                    })
                    .collect(),
            }
        }
    };
    emit_settlements(app, emit_now)
}

pub(in crate::orchestrator) fn mark_deferred_failed(
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
    batch_id: Option<u64>,
) {
    let Ok(mut flow) = state.flow.lock() else {
        return;
    };
    if let Some(item) = item_id {
        if let Some(entries) = flow
            .deferred_card_settlements
            .get_mut(&(project_id, item.to_string()))
        {
            for entry in entries.iter_mut() {
                entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
            }
        }
    }
    if let Some(id) = batch_id {
        if let Some(entries) = flow.deferred_batch_settlements.get_mut(&id) {
            for entry in entries.iter_mut() {
                entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
            }
        }
    }
}

pub(in crate::orchestrator) fn flush_card_settlements_if_settled(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
    min_outcome: Option<RequestOutcome>,
) {
    let pending = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        if has_open_branch_for_card(&flow, project_id, item_id)
            || has_open_batch_for_card(&flow, project_id, item_id)
        {
            return;
        }
        flow.deferred_card_settlements
            .remove(&(project_id, item_id.to_string()))
            .unwrap_or_default()
    };
    let pending = apply_min_outcome(pending, min_outcome);
    let _ = emit_settlements(app, pending);
}

pub(in crate::orchestrator) fn flush_batch_settlements(
    app: &AppHandle,
    state: &AppState,
    batch_id: u64,
    min_outcome: Option<RequestOutcome>,
) {
    let pending = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        flow.deferred_batch_settlements
            .remove(&batch_id)
            .unwrap_or_default()
    };
    let pending = apply_min_outcome(pending, min_outcome);
    let _ = emit_settlements(app, pending);
}

pub(in crate::orchestrator) fn flush_orphaned_batch_settlements(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    min_outcome: Option<RequestOutcome>,
) {
    let pending = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        let orphaned: Vec<u64> = flow
            .deferred_batch_settlements
            .iter()
            .filter(|(batch_id, list)| {
                !flow.batches.contains_key(batch_id)
                    && list.iter().any(|entry| entry.project_id == project_id)
            })
            .map(|(batch_id, _)| *batch_id)
            .collect();
        let mut collected = Vec::new();
        for batch_id in orphaned {
            if let Some(entries) = flow.deferred_batch_settlements.remove(&batch_id) {
                for entry in entries {
                    upsert_deferred(&mut collected, entry);
                }
            }
        }
        collected
    };
    let pending = apply_min_outcome(pending, min_outcome);
    let _ = emit_settlements(app, pending);
}

pub(super) fn apply_min_outcome(
    mut settlements: Vec<DeferredSettlement>,
    min_outcome: Option<RequestOutcome>,
) -> Vec<DeferredSettlement> {
    if let Some(min) = min_outcome {
        for entry in &mut settlements {
            entry.outcome = worst_outcome(entry.outcome, min);
        }
    }
    settlements
}
