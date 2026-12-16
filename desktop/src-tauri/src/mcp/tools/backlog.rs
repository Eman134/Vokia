use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry, Team};
use crate::db::{
    artifact_id, board_column, is_stage_finished, plan_stage_number, AgentActor, BacklogItem,
    CardOperation, CardOutcome, CardResponsible, Db, DbError, DbState, OrchestrationSnapshot,
};
use crate::orchestration::snapshot::{find_team, team_leader, team_leaders, TeamLeader};
use crate::orchestration::stages::STAGE_DONE;
use crate::orchestrator::delegation_brief::stage_brief;
use crate::orchestrator::{emit_backlog_changed, publish_plan_stage_change};

use super::super::registry::Binding;
use super::coordination::orchestration_snapshot;
use super::{
    CHECKED_MARK, UNCHECKED_MARK, refusal_or_system, to_json, ToolText,
    DEFAULT_COLUMN, EMPTY_BACKLOG, LIST_LIMIT,
    MAX_TITLE_CHARS, NO_DESCRIPTION, RECENT_ACTIVITY_COUNT,
    SYSTEM_FAILURE, TITLE_TOO_LONG, UPDATE_WITHOUT_FIELDS,
};
const USER_REQUEST_HEADING: &str = "<pedido_do_usuario> (texto literal; vale mais que a descrição e o plano. Não renomeie nem substitua nomes, números ou textos dele)";
const USER_REQUEST_END: &str = "</pedido_do_usuario>";
const STAGE_BRIEF_HEADING: &str = "Delegação desta etapa:";

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct ListArgs {
    column: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct LabelArgs {
    item_id: String,
    label: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct ResponsibleArgs {
    item_id: String,
    agent: String,
    #[serde(default)]
    public_id: Option<String>,
    #[serde(default, alias = "executionStyle")]
    execution_style: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct ItemArgs {
    item_id: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct ReadArgs {
    id: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct CreateArgs {
    title: String,
    description: Option<String>,
    team: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct UpdateArgs {
    id: String,
    title: Option<String>,
    description: Option<String>,
    effort: Option<i64>,
    #[serde(default, alias = "executionStyle")]
    execution_style: Option<String>,
    #[serde(default)]
    completed_stage_ids: Vec<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct MoveArgs {
    id: String,
    column: String,
}

pub(super) fn list_backlog(app: &AppHandle, binding: &Binding, args: ListArgs) -> ToolText {
    let filter = args
        .column
        .as_deref()
        .map(|requested| board_column(requested).map_err(|error| error.to_string()))
        .transpose()?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| refusal_or_system(&error))?;
    let snapshot = db
        .list_backlog(binding.project_id)
        .map_err(|error| refusal_or_system(&error))?;
    let matching: Vec<&BacklogItem> = snapshot
        .items
        .iter()
        .filter(|item| filter.is_none_or(|column| column_of(item) == column))
        .collect();
    if matching.is_empty() {
        return Ok(EMPTY_BACKLOG.to_string());
    }
    let skipped = matching.len().saturating_sub(LIST_LIMIT);
    let mut lines: Vec<String> = matching[skipped..]
        .iter()
        .rev()
        .map(|item| {
            let base = format!(
                "{} | {} | {} | {} | {}",
                item.id,
                item.title,
                column_of(item),
                item.who,
                item.origin
            );
            match item.closed_at {
                Some(ms) => format!("{base} | closedAt: {ms}"),
                None => base,
            }
        })
        .collect();
    if skipped > 0 {
        lines.push(format!("(mais {skipped} cards antigos não listados)"));
    }
    Ok(lines.join("\n"))
}

pub(super) fn read_card(app: &AppHandle, binding: &Binding, args: ReadArgs) -> ToolText {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| refusal_or_system(&error))?;
    card_text(db, binding.project_id, &args.id)
}

pub(crate) fn card_text(db: &Db, project_id: i64, id: &str) -> ToolText {
    let card = db
        .read_card(project_id, id)
        .map_err(|error| refusal_or_system(&error))?;
    let recent = card.activity.len().saturating_sub(RECENT_ACTIVITY_COUNT);
    let heading = match card.public_id.as_deref() {
        Some(pub_id) if pub_id != card.id => format!("Card {} ({}): {}", pub_id, card.id, card.title),
        _ => format!("Card {}: {}", card.id, card.title),
    };
    let mut lines = vec![
        heading,
        format!("Coluna: {}", column_of(&card)),
        format!("Dono: {}", card.who),
        format!("Origem: {}", card.origin),
    ];
    if let Some(style) = card.execution_style.as_deref() {
        let label = match style {
            "solo" => "Ponta a ponta (agente solo; demais agentes apenas como observadores/revisores)",
            "team" => "Time (orquestrado em etapas)",
            other => other,
        };
        lines.push(format!("Modo de execução: {label}"));
    }
    if let Some(closed_at) = card.closed_at {
        lines.push(format_closed_at(closed_at));
    }
    if let Some(request) = user_request_of(db, project_id, &card) {
        lines.push(format!("{USER_REQUEST_HEADING}\n{request}\n{USER_REQUEST_END}"));
    }
    lines.push(format!(
        "Descrição: {}",
        card.description.as_deref().unwrap_or(NO_DESCRIPTION)
    ));
    lines.extend(progress_lines(db, project_id, &card)?);
    lines.extend(
        card.activity[recent..]
            .iter()
            .map(|activity| format!("- {} {}", activity.at, activity.text)),
    );
    Ok(lines.join("\n"))
}

// Etapa de plano não recebe mensagem do usuário: herda o pedido do card pai, que é o que ela entrega.
fn user_request_of(db: &Db, project_id: i64, card: &BacklogItem) -> Option<String> {
    if let Some(request) = card.user_request.as_deref().filter(|text| !text.trim().is_empty()) {
        return Some(request.to_string());
    }
    let parent = card.parent.as_deref()?;
    db.read_card(project_id, parent)
        .ok()?
        .user_request
        .filter(|text| !text.trim().is_empty())
}

fn format_closed_at(ms: i64) -> String {
    match chrono::DateTime::from_timestamp_millis(ms) {
        Some(dt) => {
            let local = dt.with_timezone(&chrono::Local);
            format!(
                "Concluído em: {} (closedAt: {ms})",
                local.format("%d/%m/%Y, %H:%M:%S")
            )
        }
        None => format!("Concluído em: (closedAt: {ms})"),
    }
}

// Progresso por etapa: a etapa diz qual critério do plano marcar; o plano lista as etapas e os critérios marcados.
fn progress_lines(db: &Db, project_id: i64, card: &BacklogItem) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    if let Some(parent) = card.parent.as_deref() {
        lines.push(format!("Plano: {parent}"));
        if let Some(number) = plan_stage_number(parent, &card.id) {
            lines.push(format!(
                "Critério desta etapa: {} c{number}",
                artifact_id(parent)
            ));
            if let Some(lot) = db
                .plan_stage_lot(project_id, parent, card)
                .map_err(|error| refusal_or_system(&error))?
            {
                lines.push(format!("{STAGE_BRIEF_HEADING}\n{}", stage_brief(&lot)));
            }
        }
    }
    let Some(children) = &card.children else {
        return Ok(lines);
    };
    lines.push(format!(
        "Etapas concluídas: {} de {}",
        children.done, children.total
    ));
    for stage in db
        .plan_stages(project_id, &card.id)
        .map_err(|error| refusal_or_system(&error))?
    {
        lines.push(format!("- {}: {}", stage.id, column_of(&stage)));
    }
    for criterion in db
        .plan_criteria(project_id, &card.id)
        .map_err(|error| refusal_or_system(&error))?
    {
        let mark = if criterion.done { CHECKED_MARK } else { UNCHECKED_MARK };
        lines.push(format!("- {mark} {}: {}", criterion.id, criterion.text));
    }
    Ok(lines)
}

pub(super) fn ensure_title_length(title: &str) -> Result<(), String> {
    if title.trim().chars().count() > MAX_TITLE_CHARS {
        return Err(TITLE_TOO_LONG.to_string());
    }
    Ok(())
}

pub(super) fn create_card(app: &AppHandle, binding: &Binding, args: CreateArgs) -> ToolText {
    ensure_title_length(&args.title)?;
    let responsible = if binding.agent == Agent::ember() {
        ember_card_responsible(app, binding.project_id, args.team.as_deref())?
    } else {
        None
    };
    apply(
        app,
        binding,
        CardOperation::Create {
            title: args.title,
            description: args.description,
            responsible,
        },
    )
}

fn leaders_text(leaders: &[TeamLeader], team: &Team) -> String {
    leaders
        .iter()
        .map(|entry| {
            format!(
                "{} (líder {})",
                entry.team_name,
                team.name_of(&entry.leader)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn leaders_or_none(context: &LeaderContext) -> String {
    let leaders = context.leaders();
    if leaders.is_empty() {
        "nenhum".to_string()
    } else {
        leaders_text(&leaders, &context.team)
    }
}

// Sem nenhum time com líder disponível o Ember cria o card para si, como antes dos times.
fn ember_card_responsible(
    app: &AppHandle,
    project_id: i64,
    requested: Option<&str>,
) -> Result<Option<CardResponsible>, String> {
    let Some(context) = LeaderContext::load(app, project_id)? else {
        return Ok(None);
    };
    let requested = requested.map(str::trim).filter(|team| !team.is_empty());
    let Some(requested) = requested else {
        if context.leaders().is_empty() {
            return Ok(None);
        }
        return Err(format!(
            "Informe o time do card no campo team. Times com líder disponível: {}.",
            leaders_or_none(&context)
        ));
    };
    let Some(orch_team) = find_team(&context.snapshot, requested) else {
        let teams: Vec<String> = context
            .snapshot
            .teams
            .iter()
            .map(|team| format!("{} ({})", team.id, team.name))
            .collect();
        return Err(format!(
            "Não existe o time {requested}. Times: {}.",
            teams.join(", ")
        ));
    };
    let Some(entry) = team_leader(&context.snapshot, orch_team, &context.team, &context.paused)
    else {
        return Err(format!(
            "O time {} não tem líder disponível. Times com líder disponível: {}.",
            orch_team.name,
            leaders_or_none(&context)
        ));
    };
    Ok(Some(CardResponsible {
        leader_name: context.team.name_of(&entry.leader).to_string(),
        team_name: entry.team_name,
        leader: entry.leader,
    }))
}

// Mapa global, elenco e pausas do projeto da troca: tudo o que a regra de líder disponível lê.
struct LeaderContext {
    snapshot: OrchestrationSnapshot,
    team: Team,
    paused: Vec<Agent>,
}

impl LeaderContext {
    // Sem banco ou sem times cadastrados não há líder a exigir.
    fn load(app: &AppHandle, project_id: i64) -> Result<Option<Self>, String> {
        let Some(snapshot) = orchestration_snapshot(app)? else {
            return Ok(None);
        };
        if snapshot.teams.is_empty() {
            return Ok(None);
        }
        let team = app
            .state::<AgentRegistry>()
            .team()
            .map_err(|_| SYSTEM_FAILURE.to_string())?;
        let state = app.state::<DbState>();
        let db = state.require().map_err(|_| SYSTEM_FAILURE.to_string())?;
        let paused = db
            .project_paused_agents(project_id)
            .map_err(|_| SYSTEM_FAILURE.to_string())?;
        Ok(Some(Self {
            snapshot,
            team,
            paused,
        }))
    }

    fn leaders(&self) -> Vec<TeamLeader> {
        team_leaders(&self.snapshot, &self.team, &self.paused)
    }
}

// O Ember só delega a líderes; o card sem responsável de verdade passa ao líder escolhido.
pub(super) fn ember_delegation_to_leader(
    app: &AppHandle,
    binding: &Binding,
    helper: &Agent,
    item_id: Option<&str>,
) -> Result<(), String> {
    let Some(context) = LeaderContext::load(app, binding.project_id)? else {
        return Ok(());
    };
    let leaders = context.leaders();
    if leaders.is_empty() {
        return Ok(());
    }
    if !leaders.iter().any(|entry| entry.leader == *helper) {
        return Err(format!(
            "{name} não é líder de time. Delegue ao líder do time ({}) e peça na task que ele repasse o pedido a {name}.",
            leaders_text(&leaders, &context.team),
            name = context.team.name_of(helper),
        ));
    }
    let Some(item) = item_id else {
        return Ok(());
    };
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| refusal_or_system(&error))?;
    db.set_backlog_responsible(binding.project_id, item, helper, &context.team, Some(&binding.agent))
        .map(|_| ())
        .map_err(|error| refusal_or_system(&error))
}

pub(super) fn update_card(app: &AppHandle, binding: &Binding, args: UpdateArgs) -> ToolText {
    let has_description = args
        .description
        .as_deref()
        .is_some_and(|description| !description.trim().is_empty());
    let has_stages = !args.completed_stage_ids.is_empty();
    let has_effort = args.effort.is_some();
    let has_execution_style = args.execution_style.is_some();
    if args.title.is_none() && !has_description && !has_stages && !has_effort && !has_execution_style {
        return Err(UPDATE_WITHOUT_FIELDS.to_string());
    }
    if let Some(title) = &args.title {
        ensure_title_length(title)?;
    }

    let mut card_reply = None;
    if args.title.is_some() || has_description {
        card_reply = Some(apply(
            app,
            binding,
            CardOperation::Update {
                id: args.id.clone(),
                title: args.title,
                description: args.description,
            },
        )?);
    }

    if let Some(effort) = args.effort {
        let state = app.state::<crate::db::DbState>();
        let db = state.require().map_err(|e| e.to_string())?;
        db.set_item_effort(binding.project_id, &args.id, Some(effort))
            .map_err(|error| refusal_or_system(&error))?;
        let msg = format!("Esforço do card {} definido como Fib {}.", args.id, effort);
        record_backlog_change(app, binding, vec![msg.clone()]);
        if card_reply.is_none() && !has_stages && !has_execution_style {
            return Ok(msg);
        }
    }

    if let Some(ref style) = args.execution_style {
        let state = app.state::<crate::db::DbState>();
        let db = state.require().map_err(|e| e.to_string())?;
        db.set_item_execution_style(binding.project_id, &args.id, Some(style.as_str()))
            .map_err(|error| refusal_or_system(&error))?;
        let msg = format!("Modo de execução do card {} definido como {}.", args.id, style);
        record_backlog_change(app, binding, vec![msg.clone()]);
        if card_reply.is_none() && !has_stages {
            return Ok(msg);
        }
    }

    if !has_stages {
        return Ok(card_reply.unwrap_or_default());
    }

    let state = app.state::<crate::db::DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let completed_stages: Vec<String> = args
        .completed_stage_ids
        .iter()
        .filter_map(|stage_id| normalize_stage_id(&args.id, stage_id))
        .collect();
    for stage_id in &completed_stages {
        db.set_task_stage_state(binding.project_id, stage_id, STAGE_DONE)
            .map_err(|error| refusal_or_system(&error))?;
    }
    if !completed_stages.is_empty() {
        record_backlog_change(
            app,
            binding,
            vec![format!(
                "Etapas concluídas em {}: {}.",
                args.id,
                completed_stages.join(", ")
            )],
        );
        for stage_id in &completed_stages {
            let _ = publish_plan_stage_change(app, binding.project_id, stage_id);
        }
    }

    let orch = db.orchestration().map_err(|e| e.to_string())?;
    let plan_stages = db.plan_stages(binding.project_id, &args.id).unwrap_or_default();
    let next_stage = if !plan_stages.is_empty() {
        plan_stages
            .iter()
            .find(|stage| !stage.column.as_deref().is_some_and(is_stage_finished))
            .map(|stage| {
                let orch_stage = orch
                    .task_stages
                    .iter()
                    .find(|s| s.project_id == binding.project_id && s.item_id == stage.id);
                json!({
                    "stageId": stage.id,
                    "agent": orch_stage.map_or(stage.who.as_str(), |s| s.agent.as_str()),
                    "layerId": orch_stage.and_then(|s| s.layer_id.as_deref()),
                    "state": orch_stage.map_or("pendente", |s| s.state.as_str()),
                })
            })
    } else {
        let plan_prefix = format!("{}.", artifact_id(&args.id));
        let raw_prefix = format!("{}.", args.id);
        orch.task_stages
            .iter()
            .find(|s| {
                s.project_id == binding.project_id
                    && (s.item_id.starts_with(&plan_prefix) || s.item_id.starts_with(&raw_prefix))
                    && s.state != "concluida"
            })
            .map(|s| {
                json!({
                    "stageId": s.item_id,
                    "agent": s.agent,
                    "layerId": s.layer_id,
                    "state": s.state,
                })
            })
    };

    to_json(&json!({
        "itemId": args.id,
        "completedStages": completed_stages,
        "nextStage": next_stage,
    }))
}

fn normalize_stage_id(item_id: &str, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("plano-") {
        return Some(trimmed.to_string());
    }
    if trimmed.starts_with(&format!("{item_id}.")) {
        return Some(format!("plano-{trimmed}"));
    }
    let lot_str = trimmed.strip_prefix('c').unwrap_or(trimmed);
    if let Ok(number) = lot_str.parse::<u32>() {
        return Some(format!("{}.{number}", artifact_id(item_id)));
    }
    Some(trimmed.to_string())
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
#[serde(deny_unknown_fields)]
pub(super) struct SubmitForReviewArgs {
    item_id: Option<String>,
    note: Option<String>,
}

pub(super) fn submit_for_review(app: &AppHandle, binding: &Binding, args: SubmitForReviewArgs) -> ToolText {
    let slot_item_id = binding.slot.lock().item_id.clone();
    let item_id = args
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(slot_item_id)
        .ok_or_else(|| "Informe item_id para enviar o card para validação final.".to_string())?;
    let note = args.note.as_deref().unwrap_or("").trim();
    crate::orchestrator::validation::submit_card_for_review(
        app,
        &app.state::<crate::state::AppState>(),
        binding.project_id,
        &item_id,
        &binding.agent,
        note,
    )
    .map_err(|error| error.to_string())?;
    Ok(format!(
        "Card {item_id} enviado para In review com decisão de validação final aberta."
    ))
}

pub(super) fn move_card(app: &AppHandle, binding: &Binding, args: MoveArgs) -> ToolText {
    apply(
        app,
        binding,
        CardOperation::Move {
            id: args.id,
            column: args.column,
        },
    )
}

fn apply(app: &AppHandle, binding: &Binding, operation: CardOperation) -> ToolText {
    let (current_card, user_request) = {
        let slot = binding.slot.lock();
        (slot.item_id.clone(), slot.user_request.clone())
    };
    let actor = AgentActor {
        id: binding.agent.clone(),
        name: binding.agent_name.clone(),
        current_card,
        user_request,
    };
    let is_update = matches!(operation, CardOperation::Update { .. });
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| refusal_or_system(&error))?;
    let results = db
        .apply_card_operations(binding.project_id, &actor, &[operation])
        .map_err(|error| refusal_or_system(&error))?;
    let mut messages = Vec::new();
    let mut card_markers = Vec::new();
    let mut changed = false;
    for card in results {
        match card.outcome {
            CardOutcome::Created => {
                changed = true;
                messages.push(format!("Card {} criado: {}.", card.id, card.title));
                card_markers.push(crate::commands::entity_card::backlog_entity_card(
                    &card.id,
                    &card.title,
                    &card.column,
                ));
            }
            CardOutcome::Updated => {
                changed = true;
                messages.push(format!("Card {} atualizado: {}.", card.id, card.title));
            }
            CardOutcome::Moved => {
                changed = true;
                messages.push(format!("Card {} movido para {}.", card.id, card.column));
            }
            CardOutcome::Unchanged if is_update => {
                messages.push(format!("Card {} já está assim: nada mudou.", card.id));
            }
            CardOutcome::Unchanged => {
                messages.push(format!("Card {} já está em {}.", card.id, card.column));
            }
        }
    }
    let text = messages.join("\n");
    if changed {
        messages.extend(card_markers);
        record_backlog_change(app, binding, messages);
    }
    Ok(text)
}

fn run_backlog_op(
    app: &AppHandle,
    binding: &Binding,
    op: impl FnOnce(&Db) -> Result<String, DbError>,
) -> ToolText {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| refusal_or_system(&error))?;
    let message = op(&db).map_err(|error| refusal_or_system(&error))?;
    record_backlog_change(app, binding, vec![message.clone()]);
    Ok(message)
}

pub(super) fn add_backlog_label(app: &AppHandle, binding: &Binding, args: LabelArgs) -> ToolText {
    run_backlog_op(app, binding, |db| {
        db.add_backlog_label(binding.project_id, &args.item_id, &args.label)?;
        Ok(format!("Etiqueta {} adicionada ao card {}.", args.label.trim(), args.item_id))
    })
}

pub(super) fn remove_backlog_label(app: &AppHandle, binding: &Binding, args: LabelArgs) -> ToolText {
    run_backlog_op(app, binding, |db| {
        db.remove_backlog_label(binding.project_id, &args.item_id, &args.label)?;
        Ok(format!("Etiqueta {} removida do card {}.", args.label.trim(), args.item_id))
    })
}

pub(super) fn set_backlog_responsible(app: &AppHandle, binding: &Binding, args: ResponsibleArgs) -> ToolText {
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|_| SYSTEM_FAILURE.to_string())?;
    let name = args.agent.trim();
    let agent = team
        .named(name)
        .ok_or_else(|| DbError::ResponsibleOutsideTeam(name.to_string()).to_string())?;
    run_backlog_op(app, binding, |db| {
        db.set_backlog_responsible(binding.project_id, &args.item_id, &agent, &team, Some(&binding.agent))?;
        if let Some(ref code) = args.public_id {
            db.set_backlog_public_id(binding.project_id, &args.item_id, code)?;
        }
        if let Some(ref style) = args.execution_style {
            db.set_item_execution_style(binding.project_id, &args.item_id, Some(style.as_str()))?;
        }
        Ok(format!("Responsável do card {} definido: {}.", args.item_id, team.name_of(&agent)))
    })
}

pub(super) fn archive_backlog_item(app: &AppHandle, binding: &Binding, args: ItemArgs) -> ToolText {
    run_backlog_op(app, binding, |db| {
        db.archive_backlog_item(binding.project_id, &args.item_id)?;
        Ok(format!("Card {} arquivado.", args.item_id))
    })
}

pub(super) fn restore_backlog_item(app: &AppHandle, binding: &Binding, args: ItemArgs) -> ToolText {
    run_backlog_op(app, binding, |db| {
        db.restore_backlog_item(binding.project_id, &args.item_id)?;
        Ok(format!("Card {} restaurado.", args.item_id))
    })
}

pub(super) fn delete_backlog_item(app: &AppHandle, binding: &Binding, args: ItemArgs) -> ToolText {
    run_backlog_op(app, binding, |db| {
        db.delete_backlog_item(binding.project_id, &args.item_id)?;
        Ok(format!("Card {} removido.", args.item_id))
    })
}

pub(super) fn record_backlog_change(app: &AppHandle, binding: &Binding, messages: Vec<String>) {
    {
        let mut slot = binding.slot.lock();
        slot.confirmations.extend(messages);
        slot.changed = true;
    }
    // O banco já gravou; falha ao avisar o front não pode virar erro para o agente, que repetiria a escrita.
    let _ = emit_backlog_changed(app, binding.project_id);
}

fn column_of(item: &BacklogItem) -> &str {
    item.column.as_deref().unwrap_or(DEFAULT_COLUMN)
}
