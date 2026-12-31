use std::collections::VecDeque;

use tauri::{AppHandle, Manager};

use crate::agents::{replica_of, Agent};
use crate::db::{Db, DbState};
use crate::i18n::Locale;
use crate::session_key::SessionKey;
use crate::state::{AppState, FlowQueue, QueuedJob, RequestContext};

use super::super::error::FlowError;

const QUEUED_COMBINED_TEXT: &str = "orchestrator.queue.combined";
const QUEUED_SECTION_HEADER: &str = "orchestrator.queue.section";

fn persisted_job(app: &AppHandle, key: &SessionKey, text: String, context: RequestContext) -> QueuedJob {
    let db_id = app
        .state::<DbState>()
        .db()
        .and_then(|db| db.enqueue_flow_job(key.project_id, &key.agent, &text, &context).ok());
    QueuedJob::new(db_id, text, context)
}

pub(super) fn push_pending_job(
    app: &AppHandle,
    pending: &mut VecDeque<QueuedJob>,
    key: &SessionKey,
    text: String,
    context: RequestContext,
) {
    pending.push_back(persisted_job(app, key, text, context));
}

// Devolve true quando a sessão estava livre e o chamador deve rodar o pedido; senão ele entra na fila dela.
pub(super) fn start_or_enqueue(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    context: RequestContext,
) -> Result<bool, FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    if let Some(pending) = flow.pending.get_mut(&key) {
        let job = persisted_job(app, &key, request.to_string(), context);
        if job.context.steer {
            pending.push_front(job);
        } else {
            pending.push_back(job);
        }
        return Ok(false);
    }
    // A conversa vale antes de o turno abrir: a próxima mensagem não pode fugir para uma réplica nesse intervalo.
    let conversation = (key.project_id, key.agent.clone(), context.item_id.clone());
    match context.channel_id {
        Some(channel) => flow.agent_channels.insert(conversation, channel),
        None => flow.agent_channels.remove(&conversation),
    };
    match context.item_id {
        Some(item) => flow.running.insert(key.clone(), item),
        None => flow.running.remove(&key),
    };
    flow.pending.insert(key, VecDeque::new());
    Ok(true)
}

fn is_batchable_job(job: &QueuedJob) -> bool {
    job.context.batch.is_none()
        && !job.context.parallel
        && job.context.resumed_run.is_none()
        && job.context.reply_to.is_none()
        && !job.context.feedback
}

// Só pedidos do mesmo card e canal viram um turno: o contexto do primeiro (card, canal) vale para todos.
fn joins_queued_job(first: &QueuedJob, next: &QueuedJob) -> bool {
    is_batchable_job(next)
        && next.context.item_id == first.context.item_id
        && next.context.channel_id == first.context.channel_id
}

fn take_next_turn(deque: &mut VecDeque<QueuedJob>, out: &mut Vec<QueuedJob>) {
    let Some(first) = deque.pop_front() else {
        return;
    };
    let batchable = is_batchable_job(&first);
    out.push(first);
    if !batchable {
        return;
    }
    while deque.front().is_some_and(|next| joins_queued_job(&out[0], next)) {
        if let Some(next) = deque.pop_front() {
            out.push(next);
        }
    }
}

// Card que outra instância já executa fica na fila do dono: roubar o pedido abriria uma segunda sessão do mesmo card
// em outro worktree e sem o contexto dele.
fn card_runs_elsewhere(flow: &FlowQueue, thief: &SessionKey, item_id: Option<&str>) -> bool {
    let Some(item_id) = item_id else {
        return false;
    };
    flow.running
        .iter()
        .any(|(key, running)| key != thief && key.project_id == thief.project_id && running == item_id)
}

// A réplica ociosa leva o primeiro pedido da fila do base que não seja de card já executado por outra instância;
// os pedidos do card ocupado seguem em ordem na fila do dono.
fn steal_from_base(flow: &mut FlowQueue, thief: &SessionKey, base: &SessionKey, out: &mut Vec<QueuedJob>) {
    let Some(index) = flow.pending.get(base).and_then(|deque| {
        deque
            .iter()
            .position(|job| !card_runs_elsewhere(flow, thief, job.context.item_id.as_deref()))
    }) else {
        return;
    };
    if index == 0 {
        if let Some(deque) = flow.pending.get_mut(base) {
            take_next_turn(deque, out);
        }
    } else if let Some(job) = flow.pending.get_mut(base).and_then(|deque| deque.remove(index)) {
        out.push(job);
    }
}

// Fila vazia encerra a sessão: a chave sai de pending/running e as delegações dela deixam de valer.
pub(super) fn drain_next_jobs_with_db(
    db: Option<&Db>,
    state: &AppState,
    key: SessionKey,
) -> Result<Vec<QueuedJob>, FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let mut drained = Vec::new();
    if let Some(deque) = flow.pending.get_mut(&key) {
        take_next_turn(deque, &mut drained);
    }
    if drained.is_empty() {
        let base_key = replica_of(key.agent.as_str())
            .and_then(|(base_name, _)| Agent::from_stored(base_name))
            .map(|agent| SessionKey {
                project_id: key.project_id,
                agent,
            });
        if let Some(base_key) = base_key {
            steal_from_base(&mut flow, &key, &base_key, &mut drained);
        }
    }
    if drained.is_empty() {
        flow.pending.remove(&key);
        flow.running.remove(&key);
        flow.active_delegations
            .retain(|(project_id, agent, _), _| !(*project_id == key.project_id && agent == &key.agent));
    } else if let Some(db) = db {
        for db_id in drained.iter().filter_map(|job| job.db_id) {
            let _ = db.remove_flow_job(db_id);
        }
    }
    Ok(drained)
}

pub(super) fn combine_queued_jobs(locale: Locale, mut jobs: Vec<QueuedJob>) -> (QueuedJob, Vec<u64>) {
    if jobs.len() <= 1 {
        return (jobs.remove(0), Vec::new());
    }
    let total = jobs.len().to_string();
    let sections: Vec<String> = jobs
        .iter()
        .enumerate()
        .map(|(index, job)| {
            let header = crate::i18n::format(
                locale,
                QUEUED_SECTION_HEADER,
                &[("number", &(index + 1).to_string())],
            );
            format!("{header}\n{}", job.text.trim())
        })
        .collect();
    let extra_run_ids = jobs.iter().skip(1).filter_map(|job| job.context.run_id).collect();
    let combined_text = crate::i18n::format(
        locale,
        QUEUED_COMBINED_TEXT,
        &[("total", &total), ("requests", &sections.join("\n\n---\n\n"))],
    );
    let mut primary = jobs.remove(0);
    primary.text = combined_text;
    // O texto junto traz o cabeçalho do app e vários pedidos: não serve como pedido literal do card.
    primary.context.user_authored = false;
    (primary, extra_run_ids)
}

pub(super) fn set_running_item(
    state: &AppState,
    key: &SessionKey,
    item_id: Option<&str>,
) -> Result<(), FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    match item_id {
        Some(id) => flow.running.insert(key.clone(), id.to_string()),
        None => flow.running.remove(key),
    };
    Ok(())
}
