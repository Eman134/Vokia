use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::db::{ArtifactCriterion, BacklogItem, DbError, DbState, HandoffDraft};
use crate::events::{AgentState, DecisionKind, Speaker};
use crate::i18n::{self, locale_from_app};
use crate::mcp::SlotDecision;
use crate::orchestration::snapshot::{leader_of, placement_of};
use crate::state::{AppState, RequestContext};

use super::emit::{emit_backlog_changed, emit_feed_note_scoped, emit_state, now_millis};
use super::error::FlowError;
use super::advisor;
use super::flow::{handle_request, handle_request_from, load_orchestration, report_failure};
use super::turns::open_decision;

// Tentativas da validação automática antes de passar a decisão ao usuário.
pub(crate) const AUTO_VALIDATION_MAX_ATTEMPTS: i64 = 2;

const VALIDATION_TITLE: &str = "Validação final";
pub(super) const VALIDATION_RETURN: &str = "Devolver";
const VALIDATION_CONCLUDE: &str = "Concluir";
const FINAL_VALIDATION_AUTOMATIC: &str = "automatica";
const CLOSED_BY_USER: &str = "usuario";
const CLOSED_BY_AUTOMATIC: &str = "automatico";
const RETURN_ACTION: &str = "devolver";
const RETURN_KIND: &str = "implementar";
const NO_CRITERIA: &str = "sem critérios de aceite";

pub(crate) enum FinalCheck {
    Passed { met: usize, total: usize },
    Failed(Vec<String>),
}

// Validação automática: critérios todos marcados (ao menos um), subtarefas concluídas, sem decisão aberta no card
// e execução terminada. Não roda comando de teste do projeto.
pub(crate) fn evaluate(item: &BacklogItem, open_decision: bool, finished: bool) -> FinalCheck {
    evaluate_with_plan(item, &[], open_decision, finished)
}

fn evaluate_with_plan(
    item: &BacklogItem,
    plan_criteria: &[ArtifactCriterion],
    open_decision: bool,
    finished: bool,
) -> FinalCheck {
    let mut reasons = Vec::new();
    let mut total = item.criteria.len();
    for criterion in item.criteria.iter().filter(|criterion| !criterion.done) {
        reasons.push(format!("critério '{}' não marcado", criterion.text));
    }
    for criterion in plan_criteria {
        if item.criteria.iter().any(|existing| existing.id == criterion.id) {
            continue;
        }
        total += 1;
        if !criterion.done {
            reasons.push(format!("critério '{}' não marcado", criterion.text));
        }
    }
    if total == 0 {
        reasons.push(NO_CRITERIA.to_string());
    }
    if let Some(children) = &item.children {
        let open = children.total.saturating_sub(children.done);
        if open > 0 {
            reasons.push(format!("{open} de {} subtarefas abertas", children.total));
        }
    }
    if open_decision {
        reasons.push("há decisão aberta no card".to_string());
    }
    if !finished {
        reasons.push("a execução não terminou".to_string());
    }
    if reasons.is_empty() {
        FinalCheck::Passed { met: total, total }
    } else {
        FinalCheck::Failed(reasons)
    }
}

pub(super) fn has_pending_card_work(app: &AppHandle, project_id: i64, item_id: &str) -> bool {
    !pending_card_work(app, project_id, item_id).is_empty()
}

// O que falta no card, para mostrar a quem o executa: critérios abertos com o id que a tool de marcar recebe.
pub(super) fn pending_card_work(app: &AppHandle, project_id: i64, item_id: &str) -> Vec<String> {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Vec::new();
    };
    let Ok(item) = db.read_card(project_id, item_id) else {
        return Vec::new();
    };
    let plan_criteria = db.plan_criteria(project_id, &item.id).unwrap_or_default();
    let card = item.criteria.iter().filter(|criterion| !criterion.done).map(|criterion| (&criterion.id, &criterion.text));
    let plan = plan_criteria.iter().filter(|criterion| !criterion.done).map(|criterion| (&criterion.id, &criterion.text));
    let mut pending: Vec<String> = card.chain(plan).map(|(id, text)| format!("{id}: {text}")).collect();
    let open = item.children.as_ref().map_or(0, |children| children.total.saturating_sub(children.done));
    if open > 0 {
        let count = open.to_string();
        pending.push(crate::i18n::format(crate::i18n::locale_from_app(app), "orchestrator.wake.openStages", &[("count", &count)]));
    }
    pending
}

// O último ramo do card chegou ao fim: avalia critérios/etapas antes de mover para In review.
pub(super) async fn on_flow_end(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    project_id: i64,
    item_id: &str,
    speaker: &Agent,
    finished: bool,
) -> Result<(), FlowError> {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Ok(());
    };
    let item = match db.read_card(project_id, item_id) {
        Ok(item) => item,
        Err(DbError::BacklogItemNotFound(_)) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    if item.column.as_deref() == Some("Done") {
        return Ok(());
    }
    let locale = locale_from_app(app);
    if !finished {
        if item.column.as_deref() == Some("In review") {
            db.advance_card(project_id, item_id, "In progress")?;
        }
        let text = i18n::format(locale, "orchestrator.validation.branchStopped", &[("item", item_id)]);
        record_validation_note(app, db, project_id, item_id, speaker, &text)?;
        return emit_backlog_changed(app, project_id);
    }
    let snapshot = load_orchestration(app)?;
    let leader = Agent::from_stored(&item.who)
        .filter(|agent| team.profile(agent).is_some())
        .unwrap_or_else(|| leader_of(snapshot.as_ref()));
    let automatic = snapshot.as_ref().is_some_and(|snapshot| {
        placement_of(snapshot, &leader)
            .and_then(|placement| {
                snapshot
                    .teams
                    .iter()
                    .find(|orch_team| orch_team.id == placement.team_id)
            })
            .is_some_and(|orch_team| orch_team.final_validation == FINAL_VALIDATION_AUTOMATIC)
    });
    let open_decision = has_open_decision(state, project_id, item_id)?;
    let plan_criteria = db.plan_criteria(project_id, &item.id).unwrap_or_default();
    let mut check = if plan_criteria.is_empty() {
        evaluate(&item, open_decision, finished)
    } else {
        evaluate_with_plan(&item, &plan_criteria, open_decision, finished)
    };
    let has_pending = matches!(&check, FinalCheck::Failed(reasons) if reasons != &[NO_CRITERIA]);
    if has_pending {
        if let FinalCheck::Failed(reasons) = check {
            let motive = reasons.join("; ");
            if !automatic {
                if item.column.as_deref() != Some("In progress") {
                    db.advance_card(project_id, item_id, "In progress")?;
                }
                let text = i18n::format(
                    locale,
                    "orchestrator.validation.notOpened",
                    &[("item", item_id), ("motive", &motive)],
                );
                record_validation_note(app, db, project_id, item_id, &leader, &text)?;
                return emit_backlog_changed(app, project_id);
            }
            return handle_auto_validation_failure(
                app, state, db, &leader, speaker, project_id, &item, &motive,
            );
        }
    }
    if !automatic {
        db.advance_card(project_id, item_id, "In review")?;
        super::flow::clear_obsolete_card_wakes(app, state, project_id, item_id);
        return emit_backlog_changed(app, project_id);
    }
    if matches!(check, FinalCheck::Passed { .. }) {
        match super::verification_gate::run_for_project(app, project_id, Some(item_id)).await {
            Ok(report) => {
                if !report.skipped {
                    if report.passed {
                        let _ = db.add_card_activity(
                            project_id,
                            item_id,
                            &format!("Verification Gate aprovado: {}", report.summary),
                        );
                    } else {
                        let tail = report.failure_tail.unwrap_or(report.summary);
                        check = FinalCheck::Failed(vec![tail]);
                    }
                }
            }
            Err(error) => {
                // Fail-closed: erro ao executar o verification gate impede fechamento automático silencioso.
                check = FinalCheck::Failed(vec![format!("Verification Gate falhou ao executar: {error}")]);
            }
        }
    }
    if matches!(check, FinalCheck::Passed { .. }) {
        if let Some(objection) = advisor::review_delivery(app, project_id, item_id).await {
            check = FinalCheck::Failed(vec![format!("revisão do Advisor: {objection}")]);
        }
    }
    match check {
        FinalCheck::Passed { met, total } => {
            db.advance_card(project_id, item_id, "In review")?;
            db.close_card(project_id, item_id, CLOSED_BY_AUTOMATIC)?;
            super::flow::clear_obsolete_card_wakes(app, state, project_id, item_id);
            let met = met.to_string();
            let total = total.to_string();
            let text = i18n::format(
                locale,
                "orchestrator.validation.autoClosed",
                &[("item", item_id), ("met", &met), ("total", &total)],
            );
            super::flow::schedule_done_cleanup(app, project_id, item_id);
            record_validation_note(app, db, project_id, item_id, &leader, &text)?;
            emit_backlog_changed(app, project_id)
        }
        FinalCheck::Failed(reasons) if reasons == [NO_CRITERIA] => {
            db.advance_card(project_id, item_id, "In review")?;
            super::flow::clear_obsolete_card_wakes(app, state, project_id, item_id);
            emit_backlog_changed(app, project_id)?;
            open_manual_validation(
                app,
                state,
                &leader,
                project_id,
                &item,
                "Validação automática: sem critérios de aceite.",
            )
        }
        FinalCheck::Failed(reasons) => {
            let motive = reasons.join("; ");
            handle_auto_validation_failure(
                app, state, db, &leader, speaker, project_id, &item, &motive,
            )
        }
    }
}

fn record_validation_note(
    app: &AppHandle,
    db: &crate::db::Db,
    project_id: i64,
    item_id: &str,
    agent: &Agent,
    text: &str,
) -> Result<(), FlowError> {
    db.add_card_activity(project_id, item_id, text)?;
    emit_feed_note_scoped(
        app,
        project_id,
        Speaker::from(agent.clone()),
        text,
        now_millis()?,
        None,
        Some(item_id),
    )
}

#[allow(clippy::too_many_arguments)]
fn handle_auto_validation_failure(
    app: &AppHandle,
    state: &AppState,
    db: &crate::db::Db,
    leader: &Agent,
    speaker: &Agent,
    project_id: i64,
    item: &BacklogItem,
    motive: &str,
) -> Result<(), FlowError> {
    if item.auto_attempts + 1 >= AUTO_VALIDATION_MAX_ATTEMPTS {
        if item.column.as_deref() != Some("In review") {
            db.advance_card(project_id, &item.id, "In review")?;
            super::flow::clear_obsolete_card_wakes(app, state, project_id, &item.id);
            emit_backlog_changed(app, project_id)?;
        }
        let note = format!("Validação automática: {motive}.");
        return open_manual_validation(app, state, leader, project_id, item, &note);
    }
    db.bump_auto_attempts(project_id, &item.id)?;
    db.add_card_activity(
        project_id,
        &item.id,
        &format!("Não concluí {}: {motive}.", item.id),
    )?;
    if item.column.as_deref() != Some("In progress") {
        db.advance_card(project_id, &item.id, "In progress")?;
    }
    emit_backlog_changed(app, project_id)?;
    send_back(app, Some(db), leader, speaker, project_id, item, motive)
}

pub(crate) fn submit_card_for_review(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
    leader: &Agent,
    note: &str,
) -> Result<(), FlowError> {
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    let mut item = db.read_card(project_id, item_id)?;
    while let Some(parent_id) = item.parent.as_deref() {
        item = db.read_card(project_id, parent_id)?;
    }
    if let Ok(report) = super::verification_gate::run_for_project_blocking(app, project_id, Some(&item.id)) {
        if !report.skipped {
            if report.passed {
                let _ = db.add_card_activity(
                    project_id,
                    &item.id,
                    &format!("Verification Gate aprovado: {}", report.summary),
                );
            } else {
                let tail = report.failure_tail.unwrap_or_else(|| report.summary.clone());
                let attempt = item.auto_attempts + 1;
                if attempt >= report.max_attempts {
                    let _ = db.add_card_activity(
                        project_id,
                        &item.id,
                        &format!("Verification Gate bloqueado após {attempt} tentativa(s): {}", report.summary),
                    );
                    let _ = open_decision(
                        app,
                        state,
                        leader,
                        project_id,
                        Some(&item.id),
                        &item.title,
                        SlotDecision {
                            kind: DecisionKind::AcaoManual,
                            title: "Verification Gate falhou".to_string(),
                            detail: tail.clone(),
                            options: vec!["Tentar novamente".to_string(), "Ignorar e revisar".to_string()],
                            questions: Vec::new(),
                        },
                    );
                    let _ = emit_state(
                        app,
                        project_id,
                        leader.clone(),
                        AgentState::Waiting,
                        Some(&item.id),
                    );
                    return Err(FlowError::VerificationFailed(format!(
                        "Verification Gate atingiu o limite de {attempt} tentativa(s) e pausou para decisão do usuário:\n{tail}"
                    )));
                }
                db.bump_auto_attempts(project_id, &item.id)?;
                db.add_card_activity(
                    project_id,
                    &item.id,
                    &format!("Verification Gate falhou (tentativa {attempt}/{}): {}", report.max_attempts, report.summary),
                )?;
                emit_backlog_changed(app, project_id)?;
                return Err(FlowError::VerificationFailed(tail));
            }
        }
    }
    if item.column.as_deref() != Some("Done") && item.column.as_deref() != Some("In review") {
        db.advance_card(project_id, &item.id, "In review")?;
        emit_backlog_changed(app, project_id)?;
    }
    super::flow::clear_obsolete_card_wakes(app, state, project_id, &item.id);
    open_manual_validation(app, state, leader, project_id, &item, note)
}

fn open_manual_validation(
    app: &AppHandle,
    state: &AppState,
    leader: &Agent,
    project_id: i64,
    item: &BacklogItem,
    note: &str,
) -> Result<(), FlowError> {
    let detail = format!(
        "Etapas do fluxo concluídas para {} · {}. {note}",
        item.id, item.title
    );
    open_decision(
        app,
        state,
        leader,
        project_id,
        Some(&item.id),
        &item.title,
        SlotDecision {
            kind: DecisionKind::Validacao,
            title: VALIDATION_TITLE.to_string(),
            detail: detail.trim().to_string(),
            options: vec![
                VALIDATION_CONCLUDE.to_string(),
                VALIDATION_RETURN.to_string(),
            ],
            questions: Vec::new(),
        },
    )?;
    emit_state(
        app,
        project_id,
        leader.clone(),
        AgentState::Waiting,
        Some(&item.id),
    )
}

fn has_open_decision(state: &AppState, project_id: i64, item_id: &str) -> Result<bool, FlowError> {
    let decisions = state
        .decisions
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?;
    Ok(decisions.values().any(|decision| {
        decision.project_id == project_id && decision.item_id.as_deref() == Some(item_id)
    }))
}

// O líder devolve a task a quem chegou ao fim, com o motivo; o pedido roda em segundo plano para não prender a troca atual.
fn send_back(
    app: &AppHandle,
    db: Option<&crate::db::Db>,
    leader: &Agent,
    speaker: &Agent,
    project_id: i64,
    item: &BacklogItem,
    motive: &str,
) -> Result<(), FlowError> {
    if let Some(db) = db {
        db.record_handoff(
            project_id,
            &HandoffDraft {
                run_id: None,
                from_agent: leader.to_string(),
                to_agent: speaker.to_string(),
                from_layer: None,
                to_layer: None,
                action: RETURN_ACTION.to_string(),
                kind: RETURN_KIND.to_string(),
                item_id: Some(item.id.clone()),
                return_count: 0,
                message_id: None,
                event: None,
                edge_id: None,
            },
        )?;
    }
    advisor::reevaluate_after_return(app, project_id, &item.id, speaker, motive);
    let text = format!("Devolvo {} · {}: {motive}.", item.id, item.title);
    let context = RequestContext::new(None, Some(item.id.clone()), None);
    let app = app.clone();
    let (leader, speaker) = (leader.clone(), speaker.clone());
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let sent = handle_request_from(
            &app,
            &state,
            &text,
            Speaker::from(leader),
            speaker,
            project_id,
            context,
        )
        .await;
        if let Err(error) = sent {
            let _ = report_failure(&app, project_id, &error);
        }
    });
    Ok(())
}

// "Concluir" na validação final: o usuário fecha o card; nenhum agente recebe mensagem.
pub(super) fn conclude_card(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
) -> Result<(), FlowError> {
    let db_state = app.state::<DbState>();
    let db = db_state
        .require()
        .map_err(|error| FlowError::DatabaseUnavailable(error.to_string()))?;
    db.close_card(project_id, item_id, CLOSED_BY_USER)?;
    db.add_card_activity(project_id, item_id, &format!("Usuário concluiu {item_id}."))?;
    super::flow::clear_obsolete_card_wakes(app, &app.state::<AppState>(), project_id, item_id);
    super::flow::schedule_done_cleanup(app, project_id, item_id);
    emit_backlog_changed(app, project_id)
}

// Devolver (da decisão ou do botão Reabrir): o motivo é obrigatório e o líder recebe a task de volta.
pub(crate) async fn return_task(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
    motive: &str,
) -> Result<(), FlowError> {
    let motive = motive.trim();
    if motive.is_empty() {
        return Err(DbError::ReturnMotiveRequired.into());
    }
    let db_state = app.state::<DbState>();
    let db = db_state
        .require()
        .map_err(|error| FlowError::DatabaseUnavailable(error.to_string()))?;
    let item = db.read_card(project_id, item_id)?;
    db.reopen_card(project_id, item_id)?;
    db.add_card_activity(
        project_id,
        item_id,
        &format!("Usuário devolveu {item_id}: {motive}."),
    )?;
    emit_backlog_changed(app, project_id)?;
    let team = app
        .state::<crate::agents::AgentRegistry>()
        .team()
        .map_err(FlowError::Team)?;
    let snapshot = load_orchestration(app)?;
    let leader = Agent::from_stored(&item.who)
        .filter(|agent| team.profile(agent).is_some())
        .unwrap_or_else(|| leader_of(snapshot.as_ref()));
    let text = format!("Devolvi {item_id} · {}: {motive}", item.title);
    let context = RequestContext::new(None, Some(item_id.to_string()), None);
    super::flow::mark_user_order(state, project_id, item_id)?;
    handle_request(app, state, &text, leader, project_id, context)
        .await
        .map(|_| ())
}
