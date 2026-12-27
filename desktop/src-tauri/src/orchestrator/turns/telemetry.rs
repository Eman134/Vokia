use std::time::Instant;

use tauri::Manager;

use crate::agents::Agent;
use crate::claude::{TurnActivity, TurnUsage};
use crate::db::{
    work_steps_session_key, DbState, NewTurnWorkSteps,
    NewUsageRecord, UsageOutcome,
};
use crate::events::VokiaEvent;
use crate::orchestration::snapshot::placement_of;
use crate::task::TaskKind;

use super::exchange::Exchange;
use super::super::continuation::ContinuationTrigger;
use super::super::emit::{
    emit, emit_backlog_changed, now_millis,
};
use super::super::error::FlowError;

// Persiste métricas de uso desacopladas das mensagens; nunca grava texto de prompt nem resposta.
pub(in crate::orchestrator) fn record_turn_usage(
    exchange: &Exchange<'_>,
    speaker: &Agent,
    usage: &mut TurnUsage,
    duration_ms: u64,
) {
    record_usage_with_outcome(exchange, speaker, usage, duration_ms, UsageOutcome::Ok);
}

pub(in crate::orchestrator) fn record_usage_with_outcome(
    exchange: &Exchange<'_>,
    speaker: &Agent,
    usage: &mut TurnUsage,
    duration_ms: u64,
    outcome: UsageOutcome,
) {
    let occurred_at = match now_millis() {
        Ok(ms) => ms as i64,
        Err(_) => return,
    };
    let origin = usage_origin_for(exchange, speaker);
    let record = NewUsageRecord::from_turn_usage(
        occurred_at,
        Some(exchange.key.project_id),
        exchange.item_id.map(str::to_string),
        speaker.as_str(),
        origin,
        usage,
        duration_ms,
    )
    .with_outcome(outcome);
    if usage.cost_usd.is_none() {
        usage.cost_usd = record.cost_usd_estimated;
    }
    if let Some(db) = exchange.app.state::<DbState>().db() {
        db.flag_heavy_turn(usage);
        let _ = db.record_usage(&record);
    }
}

// Persiste resumo compacto [work steps] do turno no SQLite sem nunca bloquear a conversa.
pub(in crate::orchestrator) fn record_turn_work_steps(
    exchange: &Exchange<'_>,
    speaker: &Agent,
    activity: Option<&TurnActivity>,
    provider: Option<&str>,
) {
    let Some(activity) = activity else {
        return;
    };
    let collector = super::super::work_steps::WorkStepCollector::from_turn_activity(activity);
    let Some(formatted) = collector.format(crate::i18n::locale_from_app(exchange.app)) else {
        return;
    };
    let created_at = match now_millis() {
        Ok(ms) => ms as i64,
        Err(_) => return,
    };
    let session_key = work_steps_session_key(
        exchange.key.project_id,
        speaker.as_str(),
        exchange.item_id,
    );
    let record = NewTurnWorkSteps {
        project_id: exchange.key.project_id,
        agent: speaker.as_str(),
        session_key: &session_key,
        card_id: exchange.item_id,
        provider,
        block: &formatted.block,
        step_count: formatted.step_count,
        omitted_count: formatted.omitted_count,
        created_at,
    };
    if let Some(db) = exchange.app.state::<DbState>().db() {
        let _ = db.insert_turn_work_steps(&record);
        if let Some(card_id) = exchange.item_id {
            crate::commands::learning::prepopulate_triage_graph_from_work_steps(
                db,
                exchange.key.project_id,
                card_id,
                speaker.as_str(),
                &formatted.block,
            );
        }
    }
}

// O histórico do protótipo mostra a conversa real do turno em que o agente gravou nele, sem adivinhar pelo horário.
pub(in crate::orchestrator) fn record_turn_artifact_exchange(
    exchange: &Exchange<'_>,
    speaker: &Agent,
    started: Instant,
    prompt: &str,
    response: &str,
) {
    let Ok(now) = now_millis() else {
        return;
    };
    let since_ms = now as i64 - started.elapsed().as_millis() as i64;
    if let Some(db) = exchange.app.state::<DbState>().db() {
        if let Err(error) =
            db.attach_turn_to_artifact_versions(exchange.key.project_id, speaker.as_str(), since_ms, prompt, response)
        {
            crate::diagnostics::log_warn!("[artifact_history] conversa do turno de {speaker} não vinculada: {error}");
        }
    }
}

pub(super) fn usage_origin_for(exchange: &Exchange<'_>, speaker: &Agent) -> &'static str {
    let is_review_layer = exchange.orchestration.is_some_and(|snapshot| {
        placement_of(snapshot, speaker)
            .and_then(|placement| snapshot.layers.iter().find(|l| l.id == placement.layer_id))
            .is_some_and(|layer| layer.kind == "revisar")
    });
    if is_review_layer {
        return "review";
    }
    if exchange.item_id.is_some() {
        return "card";
    }
    if speaker == &Agent::ember() && exchange.definition.kind == TaskKind::Demanda {
        return "triage";
    }
    "quick"
}

pub(super) fn emit_turn_continuation(
    exchange: &Exchange<'_>,
    speaker: &Agent,
    trigger: ContinuationTrigger,
    attempt: u32,
    max_attempts: u32,
    marker: &str,
) -> Result<(), FlowError> {
    let project_id = exchange.key.project_id;
    let time = now_millis()?;
    if let Some(item_id) = exchange.item_id {
        if let Some(db) = exchange.app.state::<DbState>().db() {
            if db.add_card_activity(project_id, item_id, marker).is_ok() {
                let _ = emit_backlog_changed(exchange.app, project_id);
            }
        }
    }
    emit(
        exchange.app,
        VokiaEvent::TurnContinuation {
            project_id,
            agent: speaker.clone(),
            trigger,
            attempt,
            max_attempts,
            marker: marker.to_string(),
            time,
            channel_id: exchange.channel_id,
            item_id: exchange.item_id.map(str::to_string),
        },
    )
}
