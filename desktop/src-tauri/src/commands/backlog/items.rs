use serde::Deserialize;
use tauri::{AppHandle, Manager, State};

use crate::agents::{Agent, AgentError, AgentRegistry};
use crate::db::{
    AgentActor, BacklogItem, BacklogSnapshot, CardOperation, CardResult, DbState, ItemPlanInput,
    NewCard,
};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::{self, emit_backlog_changed};

use super::super::artifacts::notify_artifacts_changed;
use super::super::card_workspace::{self, CardWorkspaceInput};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectIdArgs {
    pub project_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveBacklogItemArgs {
    pub project_id: i64,
    pub item: BacklogItem,
    // O card como a tela o tinha antes da edição: só o que mudou em relação a ele é gravado.
    pub base: Option<BacklogItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateBacklogItemArgs {
    pub project_id: i64,
    pub request: NewCard,
    pub workspace: Option<CardWorkspaceInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateRequestFromProposalArgs {
    pub project_id: i64,
    pub agent: Agent,
    pub title: String,
    pub detail: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BacklogItemArgs {
    pub project_id: i64,
    pub item_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteBacklogItemArgs {
    pub project_id: i64,
    pub item_id: String,
    #[serde(default)]
    pub cascade: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveItemPlanArgs {
    pub project_id: i64,
    pub item_id: String,
    pub plan: ItemPlanInput,
}

pub(crate) fn list_backlog_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<BacklogSnapshot, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_backlog(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn save_backlog_item_exec(
    app: &AppHandle,
    args: SaveBacklogItemArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    match &args.base {
        Some(base) => db.save_backlog_edit(args.project_id, base, &args.item),
        None => db.save_backlog_item(args.project_id, &args.item),
    }
    .map_err(|error| error.to_string())?;
    // A tela já tem o que gravou; só o card da execução precisa refletir critério, título ou coluna editados nela.
    orchestrator::task_card::on_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) async fn create_backlog_item_exec(
    app: &AppHandle,
    args: CreateBacklogItemArgs,
) -> Result<BacklogItem, String> {
    if let Some(workspace) = &args.workspace {
        card_workspace::validate(workspace, locale_from_app(app))?;
    }
    let created = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        db.create_card(args.project_id, &args.request)
            .map_err(|error| error.to_string())?
    };
    let Some(workspace) = args.workspace else {
        return Ok(created);
    };
    let applied = card_workspace::apply(app, args.project_id, &created.id, workspace).await;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    // Card sem o ambiente pedido enganaria quem o rodar depois: some junto com o erro.
    if let Err(error) = applied {
        if let Err(cleanup) = db.delete_backlog_item(args.project_id, &created.id) {
            crate::diagnostics::log_warn!(
                "Não foi possível remover o card {} após falha no ambiente: {cleanup}",
                created.id
            );
        }
        return Err(error);
    }
    db.read_card(args.project_id, &created.id)
        .map_err(|error| error.to_string())
}

pub(crate) fn create_request_from_proposal_exec(
    app: &AppHandle,
    args: CreateRequestFromProposalArgs,
) -> Result<CardResult, String> {
    create_request_from_proposal_impl(app, &app.state::<DbState>(), args)
}

// Mesmo caminho do `create_card` do MCP: origem agente, título repetido e acima de 200 recusados pelo banco.
fn create_request_from_proposal_impl(
    app: &AppHandle,
    state: &DbState,
    args: CreateRequestFromProposalArgs,
) -> Result<CardResult, String> {
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    if team.profile(&args.agent).is_none() {
        return Err(AgentError::UnknownAgent(args.agent.to_string()).to_string());
    }
    let actor = AgentActor {
        name: team.name_of(&args.agent).to_string(),
        id: args.agent,
        current_card: None,
        user_request: None,
    };
    let db = state.require().map_err(|error| error.to_string())?;
    let operation = CardOperation::Create {
        title: args.title,
        description: args.detail,
        priority: None,
        responsible: None,
    };
    db.apply_card_operations(args.project_id, &actor, &[operation])
        .map_err(|error| error.to_string())?
        .pop()
        .ok_or_else(|| {
            i18n::text(locale_from_app(app), "commands.backlog.createdCardMissing").to_string()
        })
}

pub(crate) fn archive_backlog_item_exec(
    app: &AppHandle,
    args: BacklogItemArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.archive_backlog_item(args.project_id, &args.item_id)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn duplicate_backlog_item_exec(
    app: &AppHandle,
    args: BacklogItemArgs,
) -> Result<BacklogItem, String> {
    let suffix = i18n::text(locale_from_app(app), "commands.backlog.copySuffix");
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let copy = db
        .duplicate_backlog_item(args.project_id, &args.item_id, suffix)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(copy)
}

pub(crate) fn restore_backlog_item_exec(
    app: &AppHandle,
    args: BacklogItemArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.restore_backlog_item(args.project_id, &args.item_id)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn list_archived_backlog_items_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<BacklogItem>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_archived_items(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn delete_backlog_item_exec(
    app: &AppHandle,
    args: DeleteBacklogItemArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.delete_backlog_item_with_cascade(args.project_id, &args.item_id, args.cascade)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    notify_artifacts_changed(app, args.project_id);
    Ok(())
}

// A gravação já está no banco; falha ao avisar o front não vira erro para quem chamou.
pub(crate) fn notify_backlog_changed(app: &AppHandle, project_id: i64) {
    let _ = emit_backlog_changed(app, project_id);
}

pub(crate) fn with_plan_agent_ids(app: &AppHandle, mut plan: ItemPlanInput) -> ItemPlanInput {
    if let (Some(proposal), Ok(team)) = (plan.proposal.as_mut(), app.state::<AgentRegistry>().team()) {
        *proposal = crate::plan_proposal::with_agent_ids(proposal, &team);
    }
    plan
}

pub(crate) fn save_item_plan_exec(
    app: &AppHandle,
    caller: Option<&Agent>,
    args: SaveItemPlanArgs,
) -> Result<(), String> {
    {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        let plan = with_plan_agent_ids(app, args.plan);
        let plan = match caller {
            Some(_) => db
                .agent_plan(args.project_id, &args.item_id, plan)
                .map_err(|error| error.to_string())?,
            None => plan,
        };
        let approved = db
            .save_item_plan(args.project_id, &args.item_id, &plan)
            .map_err(|error| error.to_string())?;
        if approved {
            orchestrator::advisor::on_plan_approved(app, args.project_id, &args.item_id);
        }
    }
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

#[tauri::command]
pub async fn list_backlog(app: AppHandle, project_id: i64) -> Result<BacklogSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        list_backlog_exec(&app, ProjectIdArgs { project_id })
    })
    .await
    .map_err(|error| format!("Falha interna ao listar backlog: {error}"))?
}

#[tauri::command]
pub fn save_backlog_item(
    app: AppHandle,
    project_id: i64,
    item: BacklogItem,
    base: Option<BacklogItem>,
) -> Result<(), String> {
    save_backlog_item_exec(&app, SaveBacklogItemArgs { project_id, item, base })
}

#[tauri::command]
pub async fn create_backlog_item(
    app: AppHandle,
    project_id: i64,
    request: NewCard,
    workspace: Option<CardWorkspaceInput>,
) -> Result<BacklogItem, String> {
    create_backlog_item_exec(
        &app,
        CreateBacklogItemArgs {
            project_id,
            request,
            workspace,
        },
    )
    .await
}

#[tauri::command]
pub fn create_request_from_proposal(
    app: tauri::AppHandle,
    state: State<'_, DbState>,
    project_id: i64,
    agent: Agent,
    title: String,
    detail: Option<String>,
) -> Result<CardResult, String> {
    create_request_from_proposal_impl(
        &app,
        &state,
        CreateRequestFromProposalArgs {
            project_id,
            agent,
            title,
            detail,
        },
    )
}

#[tauri::command]
pub fn archive_backlog_item(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<(), String> {
    archive_backlog_item_exec(
        &app,
        BacklogItemArgs {
            project_id,
            item_id,
        },
    )
}

#[tauri::command]
pub fn duplicate_backlog_item(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<BacklogItem, String> {
    duplicate_backlog_item_exec(
        &app,
        BacklogItemArgs {
            project_id,
            item_id,
        },
    )
}

#[tauri::command]
pub fn restore_backlog_item(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<(), String> {
    restore_backlog_item_exec(
        &app,
        BacklogItemArgs {
            project_id,
            item_id,
        },
    )
}

#[tauri::command]
pub fn list_archived_backlog_items(
    app: AppHandle,
    project_id: i64,
) -> Result<Vec<BacklogItem>, String> {
    list_archived_backlog_items_exec(&app, ProjectIdArgs { project_id })
}

#[tauri::command]
pub fn delete_backlog_item(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    cascade: Option<bool>,
) -> Result<(), String> {
    delete_backlog_item_exec(
        &app,
        DeleteBacklogItemArgs {
            project_id,
            item_id,
            cascade: cascade.unwrap_or(false),
        },
    )
}

#[tauri::command]
pub fn save_item_plan(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    plan: ItemPlanInput,
) -> Result<(), String> {
    save_item_plan_exec(
        &app,
        None,
        SaveItemPlanArgs {
            project_id,
            item_id,
            plan,
        },
    )
}
