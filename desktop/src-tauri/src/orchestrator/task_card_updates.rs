use serde::Serialize;

use crate::db::{is_stage_finished, BacklogItem, Db, TaskCardUpdate, OUTCOME_DONE, OUTCOME_FAILED};
use crate::events::DecisionKind;
use crate::orchestration::stages::STAGE_DONE;

use super::error::FlowError;
use super::task_card::{TaskCardSnapshot, TaskCardStage, IN_REVIEW_COLUMN};

// Envio montado na leitura para execução anterior à tabela de envios.
const UNSAVED_UPDATE_ID: i64 = 0;

// O que faz o agente mandar o card de novo. Fila, turno e consentimento mudam o card já enviado, sem novo envio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskCardMoment {
    Andamento,
    Pergunta,
    Pausada,
    Revisao,
    Concluida,
    Parada,
    Falhou,
}

impl TaskCardMoment {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            TaskCardMoment::Andamento => "andamento",
            TaskCardMoment::Pergunta => "pergunta",
            TaskCardMoment::Pausada => "pausada",
            TaskCardMoment::Revisao => "revisao",
            TaskCardMoment::Concluida => "concluida",
            TaskCardMoment::Parada => "parada",
            TaskCardMoment::Falhou => "falhou",
        }
    }
}

fn stage_done(stage: &TaskCardStage) -> bool {
    stage.column.as_deref().is_some_and(is_stage_finished) || stage.state.as_deref() == Some(STAGE_DONE)
}

fn asks_user(kind: &str) -> bool {
    !matches!(
        DecisionKind::from_stored(kind),
        Some(DecisionKind::Consentimento | DecisionKind::Validacao)
    )
}

pub(super) fn moment_of(card: &TaskCardSnapshot) -> TaskCardMoment {
    match card.execution.outcome.as_deref() {
        Some(OUTCOME_DONE) => return TaskCardMoment::Concluida,
        Some(OUTCOME_FAILED) => return TaskCardMoment::Falhou,
        Some(_) => return TaskCardMoment::Parada,
        None => {}
    }
    if card
        .decisions
        .iter()
        .any(|decision| decision.resolved_at.is_none() && asks_user(&decision.kind))
    {
        return TaskCardMoment::Pergunta;
    }
    if card.execution.pause_requested && card.active.is_empty() {
        return TaskCardMoment::Pausada;
    }
    if card.column.as_deref() == Some(IN_REVIEW_COLUMN) && card.face.stages.iter().all(stage_done) {
        return TaskCardMoment::Revisao;
    }
    TaskCardMoment::Andamento
}

fn author_of(db: &Db, item: &BacklogItem, card: &TaskCardSnapshot, sent: &[TaskCardUpdate]) -> Result<String, FlowError> {
    let working = card.active.iter().find(|active| active.item_id == item.id);
    match (working, sent) {
        // O primeiro envio sai antes de o agente começar: quem assumir o card corrige a autoria.
        (Some(active), [] | [_]) => Ok(active.agent.as_str().to_string()),
        (_, [.., last]) => Ok(last.agent.clone()),
        (None, []) => Ok(db.responsible_of(item)?),
    }
}

fn update_of(db: &Db, item: &BacklogItem, card: &TaskCardSnapshot, sent: &[TaskCardUpdate], sent_at: i64) -> Result<TaskCardUpdate, FlowError> {
    Ok(TaskCardUpdate {
        id: UNSAVED_UPDATE_ID,
        sent_at,
        agent: author_of(db, item, card, sent)?,
        moment: moment_of(card).as_str().to_string(),
        criteria_done: card.face.criteria.iter().filter(|criterion| criterion.done).count() as i64,
        stages_done: card.face.stages.iter().filter(|stage| stage_done(stage)).count() as i64,
        face: serde_json::to_value(&card.face).map_err(FlowError::ArchiveJson)?,
    })
}

// Execução encerrada já deu a última palavra: critério marcado depois só atualiza o card final.
fn announces_same(last: &TaskCardUpdate, current: &TaskCardUpdate, ended: bool) -> bool {
    last.moment == current.moment
        && (ended || (last.criteria_done == current.criteria_done && last.stages_done == current.stages_done))
}

// Envios da execução, sempre com ao menos um.
pub(super) fn updates_of(db: &Db, item: &BacklogItem, card: &TaskCardSnapshot) -> Result<Vec<TaskCardUpdate>, FlowError> {
    let sent = db.task_card_updates(card.execution.id)?;
    if sent.is_empty() {
        return Ok(vec![update_of(db, item, card, &sent, card.execution.started_at)?]);
    }
    Ok(sent)
}

// Mudança que o usuário precisa ver vira um envio novo e congela o anterior; o resto atualiza o último envio.
pub(super) fn record(db: &Db, card: &mut TaskCardSnapshot, now: i64) -> Result<(), FlowError> {
    let item = db.read_card(card.execution.project_id, &card.execution.item_id)?;
    let sent = db.task_card_updates(card.execution.id)?;
    let sent_at = if sent.is_empty() { card.execution.started_at } else { now };
    let current = update_of(db, &item, card, &sent, sent_at)?;
    match sent.last() {
        Some(last) if announces_same(last, &current, card.execution.outcome.is_some()) => {
            if last.agent == current.agent && last.face == current.face {
                return Ok(());
            }
            db.refresh_task_card_update(last.id, &current.agent, &current.face)?;
        }
        _ => db.insert_task_card_update(card.execution.id, &current)?,
    }
    card.updates = db.task_card_updates(card.execution.id)?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/task_card_updates_tests.rs"]
mod tests;
