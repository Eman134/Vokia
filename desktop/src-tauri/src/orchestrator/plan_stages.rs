use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{is_stage_finished, is_unstarted, BacklogItem, DbState, OrchestrationSnapshot, Placement};
use crate::orchestration::snapshot::placement_of;
use crate::db::plan_stage_number;
use crate::orchestration::stages::{STAGE_DONE, TASK_DONE_EVENT};

use super::error::FlowError;
use super::checkpoint;
use super::flow::{load_orchestration, publish_stage, set_stage_state, spawn_stage_request};

const ITEM_PLACEHOLDER: &str = "{item}";
const STAGE_PLACEHOLDER: &str = "{stage}";
const NEXT_STAGE_TEXT: &str =
    "A etapa anterior do plano {item} foi concluída. Execute a etapa {stage} conforme a descrição dela no card.";
const RELEASE_LOCK_POISONED: &str = "O controle de liberação das etapas do plano falhou.";

// Evita que duas etapas concluídas ao mesmo tempo liberem a mesma etapa duas vezes.
static RELEASE_LOCK: Mutex<()> = Mutex::new(());

// Etapa concluída: libera todas as etapas ainda não iniciadas cujas dependências já terminaram, cada uma pela aresta
// `tarefa_concluida` de quem concluiu. Quando não sobra etapa, o card pai acompanha pela transição no banco.
// Etapa com ponto de revisão espera o usuário: as próximas só saem depois da aprovação (continue_after_review).
pub(crate) fn advance_plan(app: &AppHandle, project_id: i64, stage_id: &str) -> Result<(), FlowError> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(FlowError::Orchestration)?;
    let stage = db.read_card(project_id, stage_id).map_err(FlowError::Orchestration)?;
    if stage.review_gate && stage.parent.is_some() {
        return checkpoint::open(app, project_id, &stage);
    }
    release_after(app, project_id, &stage)
}

pub(crate) fn continue_after_review(app: &AppHandle, project_id: i64, stage_id: &str) -> Result<(), FlowError> {
    set_stage_state(app, project_id, stage_id, STAGE_DONE)?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(FlowError::Orchestration)?;
    let stage = db.read_card(project_id, stage_id).map_err(FlowError::Orchestration)?;
    release_after(app, project_id, &stage)
}

fn release_after(app: &AppHandle, project_id: i64, stage: &BacklogItem) -> Result<(), FlowError> {
    let Some(parent) = stage.parent.as_deref() else {
        return Ok(());
    };
    let Some(snapshot) = load_orchestration(app)? else {
        return Ok(());
    };
    let from = stage_agent(&stage.who)?;
    let from_placement = placement_of(&snapshot, &from).ok_or_else(|| {
        FlowError::PlanStage(format!("{} não está em nenhum flow.", stage.who))
    })?;
    release_ready_stages(
        app,
        project_id,
        parent,
        &snapshot,
        &from_placement.team_id,
        &stage.who,
    )
}

fn release_ready_stages(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    snapshot: &OrchestrationSnapshot,
    team_id: &str,
    completed_by: &str,
) -> Result<(), FlowError> {
    let _guard = RELEASE_LOCK.lock().map_err(|_| FlowError::PlanStage(RELEASE_LOCK_POISONED.to_string()))?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(FlowError::Orchestration)?;
    let stages = db.plan_stages(project_id, item_id).map_err(FlowError::Orchestration)?;
    let dependencies = db.plan_dependencies(project_id, item_id).map_err(FlowError::Orchestration)?;
    let finished: Vec<u32> = stages
        .iter()
        .filter(|stage| stage.column.as_deref().is_some_and(is_stage_finished))
        .filter_map(|stage| plan_stage_number(item_id, &stage.id))
        .collect();
    for stage in &stages {
        if !stage.column.as_deref().is_none_or(is_unstarted) {
            continue;
        }
        let Some(number) = plan_stage_number(item_id, &stage.id) else {
            continue;
        };
        let ready = dependencies
            .iter()
            .find(|(n, _)| *n == number)
            .is_some_and(|(_, after)| after.iter().all(|dep| finished.contains(dep)));
        if !ready {
            continue;
        }
        let owner = stage_agent(&stage.who)?;
        let edge_id = handoff_edge(snapshot, team_id, completed_by, &stage.who);
        let placement = member_placement(snapshot, team_id, &stage.who)?;
        db.start_plan_stage(project_id, &stage.id, &stage.who, &placement.layer_id, edge_id)
            .map_err(FlowError::Orchestration)?;
        publish_stage(app, project_id, &stage.id)?;
        let text = stage_text(NEXT_STAGE_TEXT, item_id, &stage.id);
        spawn_stage_request(app, project_id, &stage.id, owner, &text);
    }
    Ok(())
}

// Sem aresta entre os agentes (mesmo agente em etapas seguidas ou passagem fora do desenho do fluxo), a etapa segue sem aresta.
fn handoff_edge(
    snapshot: &OrchestrationSnapshot,
    team_id: &str,
    from: &str,
    to: &str,
) -> Option<i64> {
    if from == to {
        return None;
    }
    snapshot
        .edges
        .iter()
        .find(|edge| {
            edge.team_id == team_id
                && edge.from_node == from
                && edge.to_node == to
                && edge.when_event == TASK_DONE_EVENT
        })
        .map(|edge| edge.id)
}

fn member_placement<'a>(
    snapshot: &'a OrchestrationSnapshot,
    team_id: &str,
    agent: &str,
) -> Result<&'a Placement, FlowError> {
    snapshot
        .placements
        .iter()
        .find(|placement| placement.team_id == team_id && placement.agent_id == agent)
        .ok_or_else(|| FlowError::PlanStage(format!("{agent} não está no flow do plano.")))
}

fn stage_agent(who: &str) -> Result<Agent, FlowError> {
    Agent::from_stored(who).ok_or_else(|| FlowError::PlanStage(format!("{who} não é um agente válido.")))
}

fn stage_text(template: &str, item_id: &str, stage_id: &str) -> String {
    template
        .replace(ITEM_PLACEHOLDER, item_id)
        .replace(STAGE_PLACEHOLDER, stage_id)
}

#[cfg(test)]
#[path = "../../tests/plan_stages_tests.rs"]
mod tests;
