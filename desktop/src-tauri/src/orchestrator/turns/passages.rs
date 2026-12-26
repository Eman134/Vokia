use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{
    DbState, HandoffDraft,
};
use crate::events::VokiaEvent;
use crate::orchestration::counters::TaskCounters;
use crate::orchestration::policy::Passage;
use crate::orchestration::snapshot::placement_of;
use crate::orchestration::snapshot::{enforced, ACTION_RETURN};
use crate::orchestration::stages::{self};
use crate::state::RequestContext;

use super::exchange::Exchange;
use super::super::delegation_brief::{role_summary, BriefFields};
use super::super::emit::emit;
use super::super::error::FlowError;
use super::super::flow::{
    count_branch, dispatch_flow, dispatch_request, emit_stage,
};

// A linha `@Nome: pedido` é texto livre: vira a <tarefa>, com papel, instruções e retorno iguais aos da ferramenta.
const MOVEMENT_ERROR_PREFIX: &str = "Não foi possível registrar o movimento: ";

pub(in crate::orchestrator) fn briefed_text_delegation(exchange: &Exchange<'_>, (agent, request): (Agent, String)) -> (Agent, String) {
    let role = role_summary(exchange.app, exchange.team, exchange.orchestration, &agent);
    let request = BriefFields::from_task(&request).render(&role, None, exchange.item_id);
    (agent, request)
}

// Conta a passagem e, quando ela devolve trabalho, o retorno; a contagem vale para o limite de turnos e de passagens.
pub(in crate::orchestrator) fn count_passage(
    counters: &mut TaskCounters,
    from: &Agent,
    to: &Agent,
    passage: &Passage,
) {
    if let Some(edge_id) = passage.edge_id {
        counters.register_passage(edge_id);
    }
    if passage.action == ACTION_RETURN {
        counters.register_return(from, to);
    }
}

// Linha assíncrona: o pedido segue como ramo separado do mesmo card, e quem enviou termina o turno na entrega.
// Com `full_flow`, o ramo é um fluxo completo do líder (cadeia com os ajudantes); sem ele, retorna ao remetente ao encerrar.
pub(super) struct AsyncBranch<'a> {
    pub(super) item_id: Option<&'a str>,
    pub(super) helper: &'a Agent,
    pub(super) request: &'a str,
    pub(super) ping_seconds: Option<u64>,
    pub(super) reply_to: Agent,
    pub(super) full_flow: bool,
    pub(super) awaits_return: bool,
}

pub(super) fn dispatch_async_branch(exchange: &Exchange<'_>, branch: AsyncBranch<'_>) -> Result<(), FlowError> {
    let AsyncBranch { item_id, helper, request, ping_seconds, reply_to, full_flow, awaits_return } = branch;
    let snapshot = exchange.orchestration;
    let max_instances = snapshot
        .and_then(|snapshot| placement_of(snapshot, helper))
        .map_or(1, |placement| exchange.state.economy.max_instances_of(placement.max_instances));
    let max_parallel = super::super::economy::max_parallel_of(exchange.state, snapshot);
    let mut context = RequestContext::new(
        exchange.run_id,
        item_id.map(str::to_string),
        exchange.channel_id,
    );
    context.ping_seconds = ping_seconds;
    context.reply_to = Some(reply_to);
    context.awaits_return = awaits_return;
    count_branch(exchange.state, exchange.key.project_id, item_id)?;
    let dispatch = if full_flow {
        dispatch_flow
    } else {
        dispatch_request
    };
    dispatch(
        exchange.app,
        exchange.state,
        exchange.key.project_id,
        helper,
        request,
        context,
        max_instances,
        max_parallel,
    )
}

// Passagens da ligação na task: com card, as gravadas desde o início do ciclo dele (devolver zera); sem card, as da troca.
pub(in crate::orchestrator) fn edge_passages<'a>(
    app: &'a AppHandle,
    project_id: i64,
    item_id: Option<&'a str>,
    counters: &'a TaskCounters,
) -> impl Fn(i64) -> i64 + 'a {
    move |edge_id| {
        let state = app.state::<DbState>();
        item_id
            .and_then(|item| {
                state
                    .db()
                    .and_then(|db| db.count_edge_passages(project_id, item, edge_id).ok())
            })
            .unwrap_or_else(|| counters.passages(edge_id))
    }
}

#[allow(clippy::too_many_arguments)] // campos da passagem gravada no banco
pub(in crate::orchestrator) fn record_passage(
    app: &AppHandle,
    run_id: Option<u64>,
    project_id: i64,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    event: Option<&str>,
    from: &Agent,
    to: &Agent,
    passage: &Passage,
    request_context: Option<&str>,
) -> Result<(), FlowError> {
    let state = app.state::<DbState>();
    let draft = HandoffDraft {
        run_id: run_id.and_then(|id| i64::try_from(id).ok()),
        from_agent: from.to_string(),
        to_agent: to.to_string(),
        from_layer: passage.from_layer.clone(),
        to_layer: passage.to_layer.clone(),
        action: passage.action.clone(),
        kind: passage.kind.clone(),
        item_id: item_id.map(str::to_string),
        return_count: passage.return_count,
        message_id: None,
        event: event.map(str::to_string),
        edge_id: passage.edge_id,
    };
    match state
        .require()
        .and_then(|db| db.record_handoff(project_id, &draft))
    {
        // Nada na tela depende das passagens, exceto a etapa da task com card, que sai a cada movimento.
        Ok(()) => match item_id {
            Some(item) => {
                super::super::advisor::qa_on_passage(
                    app,
                    project_id,
                    item,
                    channel_id,
                    from,
                    to,
                    request_context,
                );
                emit_stage(app, project_id, item)
            }
            None => Ok(()),
        },
        Err(error) => emit(
            app,
            VokiaEvent::Error {
                message: format!("{MOVEMENT_ERROR_PREFIX}{error}."),
            },
        ),
    }
}

// Pulo de camada recusado pelo julgamento do líder. Só vale com o julgamento ligado no flow de quem envia.
pub(super) fn skip_refusal(
    exchange: &Exchange<'_>,
    from: &Agent,
    item_id: Option<&str>,
    passage: &Passage,
) -> Option<String> {
    let snapshot = exchange.orchestration?;
    if !enforced(Some(snapshot)) {
        return None;
    }
    let judged = placement_of(snapshot, from)
        .and_then(|placement| snapshot.teams.iter().find(|team| team.id == placement.team_id))
        .is_some_and(|team| team.judge_full_flow);
    if !judged {
        return None;
    }
    let flow_mode = item_id.and_then(|item| {
        exchange
            .app
            .state::<DbState>()
            .db()
            .and_then(|db| db.task_stage(exchange.key.project_id, item).ok().flatten())
            .and_then(|stage| stage.flow_mode)
    });
    stages::skip_motive(
        &snapshot.layers,
        passage.from_layer.as_deref(),
        passage.to_layer.as_deref(),
        flow_mode.as_deref(),
    )
}

// Grava o julgamento do líder na task e leva a etapa à tela. Falha de gravação vira aviso e a troca segue.
pub(super) fn record_flow_judgment(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    leader: &Agent,
    mode: &str,
) -> Result<(), FlowError> {
    let state = app.state::<DbState>();
    match state
        .require()
        .and_then(|db| db.set_task_flow_mode(project_id, item_id, leader.as_str(), mode))
    {
        Ok(()) => emit_stage(app, project_id, item_id),
        Err(error) => emit(
            app,
            VokiaEvent::Error {
                message: format!("{MOVEMENT_ERROR_PREFIX}{error}."),
            },
        ),
    }
}
