use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{BacklogItem, DbState};
use crate::events::DecisionKind;
use crate::mcp::SlotDecision;
use crate::orchestration::stages::{STAGE_RUNNING, STAGE_WAITING};
use crate::state::{AppState, PendingDecision};

use super::error::FlowError;
use super::flow::{set_stage_state, spawn_stage_request};
use super::plan_stages::continue_after_review;
use super::turns::open_decision;

// Espelhados em src/features/decisions/decisionCopy.ts: a interface responde com o texto exato.
pub(crate) const CHECKPOINT_APPROVE: &str = "Aprovar";
pub(crate) const CHECKPOINT_ADJUST: &str = "Ajustar";
// O pedido da decisão leva a etapa: é por ele que a resposta volta ao ponto de revisão certo.
const REQUEST_PREFIX: &str = "#checkpoint:";
const DETAIL_MAX_CHARS: usize = 4000;
const ADJUST_TEXT: &str = "O usuário revisou a etapa {stage} do plano e pediu ajustes: {motive}\nRefaça o necessário e conclua a etapa de novo.";

pub(super) fn is_checkpoint(request: &str) -> bool {
    request.starts_with(REQUEST_PREFIX)
}

fn stage_of(request: &str) -> Option<&str> {
    request.strip_prefix(REQUEST_PREFIX).filter(|stage| !stage.is_empty())
}

fn stage_owner(stage: &BacklogItem) -> Result<Agent, FlowError> {
    Agent::from_stored(&stage.who)
        .ok_or_else(|| FlowError::PlanStage(format!("{} não é um agente válido.", stage.who)))
}

fn truncated(text: &str) -> String {
    match text.char_indices().nth(DETAIL_MAX_CHARS) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_string(),
    }
}

// Etapa concluída com ponto de revisão: fica aguardando e o usuário recebe o entregável para aprovar ou ajustar.
pub(super) fn open(app: &AppHandle, project_id: i64, stage: &BacklogItem) -> Result<(), FlowError> {
    let owner = stage_owner(stage)?;
    set_stage_state(app, project_id, &stage.id, STAGE_WAITING)?;
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    let detail = db
        .last_agent_reply(project_id, &stage.id)?
        .map(|reply| truncated(&reply))
        .unwrap_or_default();
    open_decision(
        app,
        &app.state::<AppState>(),
        &owner,
        project_id,
        Some(&stage.id),
        &format!("{REQUEST_PREFIX}{}", stage.id),
        SlotDecision {
            kind: DecisionKind::Revisao,
            title: stage.title.clone(),
            detail,
            options: vec![CHECKPOINT_APPROVE.to_string(), CHECKPOINT_ADJUST.to_string()],
            questions: Vec::new(),
        },
    )
}

// "Aprovar" libera as próximas etapas; "Ajustar: <motivo>" devolve a etapa a quem a fez.
pub(super) fn apply_answer(app: &AppHandle, decision: &PendingDecision, answer: &str) -> Result<(), FlowError> {
    let stage_id = stage_of(&decision.request).ok_or(FlowError::UnknownDecision)?;
    let project_id = decision.project_id;
    let Some(rest) = answer.strip_prefix(CHECKPOINT_ADJUST) else {
        return continue_after_review(app, project_id, stage_id);
    };
    let motive = rest.trim_start_matches(':').trim();
    let db_state = app.state::<DbState>();
    let stage = db_state.require()?.read_card(project_id, stage_id)?;
    let owner = stage_owner(&stage)?;
    set_stage_state(app, project_id, stage_id, STAGE_RUNNING)?;
    let text = ADJUST_TEXT.replace("{stage}", stage_id).replace("{motive}", motive);
    spawn_stage_request(app, project_id, stage_id, owner, &text);
    Ok(())
}
