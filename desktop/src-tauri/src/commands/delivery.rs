use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, OrchEventRecord};
use crate::i18n::locale_from_app;
use crate::orchestrator::git_checkpoint::{
    self, TurnCheckpoint, TurnCheckpointRestore,
};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListOrchEventsArgs {
    pub project_id: i64,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub before_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<usize>,
}

pub(crate) fn list_orch_events_exec(
    app: &AppHandle,
    args: ListOrchEventsArgs,
) -> Result<Vec<OrchEventRecord>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_orch_events(
        args.project_id,
        args.item_id.as_deref(),
        args.before_id,
        args.limit.unwrap_or(50),
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_orch_events(
    app: AppHandle,
    project_id: i64,
    item_id: Option<String>,
    before_id: Option<i64>,
    limit: Option<usize>,
) -> Result<Vec<OrchEventRecord>, String> {
    let locale = crate::i18n::locale_from_app(&app);
    tauri::async_runtime::spawn_blocking(move || {
        list_orch_events_exec(
            &app,
            ListOrchEventsArgs {
                project_id,
                item_id,
                before_id,
                limit,
            },
        )
    })
    .await
    .map_err(|error| {
        crate::i18n::format(
            locale,
            "commandsExt.delivery.listEventsFailed",
            &[("error", &error.to_string())],
        )
    })?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListTurnCheckpointsArgs {
    pub project_id: i64,
    #[serde(default)]
    pub card_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateTurnCheckpointArgs {
    pub project_id: i64,
    pub card_id: String,
    pub turn: u32,
    #[serde(default)]
    pub label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RestoreTurnCheckpointArgs {
    pub project_id: i64,
    pub ref_name: String,
    #[serde(default)]
    pub card_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreviewTurnCheckpointArgs {
    pub project_id: i64,
    pub ref_name: String,
    #[serde(default)]
    pub card_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnCheckpointPreview {
    pub ref_name: String,
    pub files_count: usize,
    pub agent_busy: bool,
    pub busy_agent: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DiffTurnCheckpointsArgs {
    pub project_id: i64,
    pub from_ref: String,
    #[serde(default)]
    pub to_ref: Option<String>,
    #[serde(default)]
    pub card_id: Option<String>,
}

fn project_repo_dir(app: &AppHandle, project_id: i64) -> Result<PathBuf, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project = db.project(project_id).map_err(|error| error.to_string())?;
    let locale = crate::i18n::locale_from_app(app);
    let trimmed = project.path.trim();
    if trimmed.is_empty() {
        return Err(crate::i18n::text(locale, "commandsExt.delivery.noLocalFolder").to_string());
    }
    Ok(PathBuf::from(trimmed))
}

fn card_id_from_ref(ref_name: &str) -> Option<String> {
    let suffix = ref_name.trim().strip_prefix("refs/vokia/")?;
    let (card, _) = suffix.rsplit_once('/')?;
    if card.is_empty() || card == "pre-restore" {
        return None;
    }
    Some(card.to_string())
}

fn card_repo_dir(
    app: &AppHandle,
    project_id: i64,
    card_id: Option<&str>,
) -> Result<PathBuf, String> {
    if let Some(card_id) = card_id.map(str::trim).filter(|s| !s.is_empty()) {
        let state = app.state::<DbState>();
        if let Ok(db) = state.require() {
            if let Ok(card) = db.read_card(project_id, card_id) {
                if let Some(wt) = card.worktree_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    let path = PathBuf::from(wt);
                    if path.is_dir() {
                        return Ok(path);
                    }
                }
            }
        }
    }
    project_repo_dir(app, project_id)
}

fn active_agent_on_card(app: &AppHandle, project_id: i64, card_id: Option<&str>) -> Option<String> {
    let card_id = card_id.map(str::trim).filter(|s| !s.is_empty())?;
    let state = app.state::<AppState>();
    let flow = state.flow.lock().ok()?;
    flow.running
        .iter()
        .find(|(key, item)| key.project_id == project_id && item.as_str() == card_id)
        .map(|(key, _)| key.agent.to_string())
}

pub(crate) fn list_turn_checkpoints_exec(
    app: &AppHandle,
    args: ListTurnCheckpointsArgs,
) -> Result<Vec<TurnCheckpoint>, String> {
    let dir = card_repo_dir(app, args.project_id, args.card_id.as_deref())?;
    git_checkpoint::list_turn_checkpoints(&dir, args.card_id.as_deref())
}

pub(crate) fn create_turn_checkpoint_exec(
    app: &AppHandle,
    args: CreateTurnCheckpointArgs,
) -> Result<TurnCheckpoint, String> {
    let dir = card_repo_dir(app, args.project_id, Some(&args.card_id))?;
    git_checkpoint::create_turn_checkpoint(&dir, &args.card_id, args.turn, &args.label)
}

pub(crate) fn preview_turn_checkpoint_exec(
    app: &AppHandle,
    args: PreviewTurnCheckpointArgs,
) -> Result<TurnCheckpointPreview, String> {
    let inferred = args.card_id.or_else(|| card_id_from_ref(&args.ref_name));
    let dir = card_repo_dir(app, args.project_id, inferred.as_deref())?;
    let files_count = git_checkpoint::count_restore_files(&dir, &args.ref_name)?;
    let busy_agent = active_agent_on_card(app, args.project_id, inferred.as_deref());
    Ok(TurnCheckpointPreview {
        ref_name: args.ref_name,
        files_count,
        agent_busy: busy_agent.is_some(),
        busy_agent,
    })
}

pub(crate) fn restore_turn_checkpoint_exec(
    app: &AppHandle,
    args: RestoreTurnCheckpointArgs,
) -> Result<TurnCheckpointRestore, String> {
    let inferred = args.card_id.or_else(|| card_id_from_ref(&args.ref_name));
    if let Some(agent) = active_agent_on_card(app, args.project_id, inferred.as_deref()) {
        let locale = locale_from_app(app);
        return Err(crate::i18n::format(
            locale,
            "commands.delivery.restoreWhileBusy",
            &[("agent", &agent)],
        ));
    }
    let dir = card_repo_dir(app, args.project_id, inferred.as_deref())?;
    git_checkpoint::restore_turn_checkpoint(&dir, &args.ref_name)
}

pub(crate) fn diff_turn_checkpoints_exec(
    app: &AppHandle,
    args: DiffTurnCheckpointsArgs,
) -> Result<String, String> {
    let inferred = args.card_id.or_else(|| card_id_from_ref(&args.from_ref));
    let dir = card_repo_dir(app, args.project_id, inferred.as_deref())?;
    git_checkpoint::diff_turn_checkpoints(&dir, &args.from_ref, args.to_ref.as_deref())
}

#[tauri::command]
pub async fn list_turn_checkpoints(
    app: AppHandle,
    project_id: i64,
    card_id: Option<String>,
) -> Result<Vec<TurnCheckpoint>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        list_turn_checkpoints_exec(&app, ListTurnCheckpointsArgs { project_id, card_id })
    })
    .await
    .map_err(|error| format!("Falha interna ao listar checkpoints: {error}"))?
}

#[tauri::command]
pub async fn create_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    card_id: String,
    turn: u32,
    label: Option<String>,
) -> Result<TurnCheckpoint, String> {
    tauri::async_runtime::spawn_blocking(move || {
        create_turn_checkpoint_exec(
            &app,
            CreateTurnCheckpointArgs {
                project_id,
                card_id,
                turn,
                label: label.unwrap_or_default(),
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao criar checkpoint: {error}"))?
}

#[tauri::command]
pub async fn restore_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    ref_name: String,
    card_id: Option<String>,
) -> Result<TurnCheckpointRestore, String> {
    tauri::async_runtime::spawn_blocking(move || {
        restore_turn_checkpoint_exec(
            &app,
            RestoreTurnCheckpointArgs {
                project_id,
                ref_name,
                card_id,
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao restaurar checkpoint: {error}"))?
}

#[tauri::command]
pub async fn preview_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    ref_name: String,
    card_id: Option<String>,
) -> Result<TurnCheckpointPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        preview_turn_checkpoint_exec(
            &app,
            PreviewTurnCheckpointArgs {
                project_id,
                ref_name,
                card_id,
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao inspecionar checkpoint: {error}"))?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunProjectChecksArgs {
    pub project_id: i64,
    #[serde(default)]
    pub card_id: Option<String>,
}

pub(crate) fn run_project_checks_exec(
    app: &AppHandle,
    args: RunProjectChecksArgs,
) -> Result<crate::orchestrator::verification_gate::GateReport, String> {
    crate::orchestrator::verification_gate::run_for_project_blocking(
        app,
        args.project_id,
        args.card_id.as_deref(),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GetCardDiffArgs {
    pub project_id: i64,
    pub item_id: String,
    #[serde(default)]
    pub scope: crate::orchestrator::card_diff::DiffScope,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DiffLineComment {
    pub path: String,
    pub line: u32,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReturnCardWithCommentsArgs {
    pub project_id: i64,
    pub item_id: String,
    #[serde(default)]
    pub comments: Vec<DiffLineComment>,
    #[serde(default)]
    pub summary: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CardIdActionArgs {
    pub project_id: i64,
    pub item_id: String,
}

pub(crate) fn get_card_diff_exec(
    app: &AppHandle,
    args: GetCardDiffArgs,
) -> Result<crate::orchestrator::card_diff::CardDiffReport, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let card = db
        .read_card(args.project_id, &args.item_id)
        .map_err(|e| e.to_string())?;
    let wt = card
        .worktree_path
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_default();
    crate::orchestrator::card_diff::compute_card_diff(&wt, &card.id, args.scope)
}

pub(crate) fn return_card_with_comments_exec(
    app: &AppHandle,
    args: ReturnCardWithCommentsArgs,
) -> Result<String, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let item = db
        .read_card(args.project_id, &args.item_id)
        .map_err(|e| e.to_string())?;
    let mut lines = Vec::new();
    if let Some(summary) = args.summary.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        lines.push(summary.to_string());
    }
    for comment in &args.comments {
        let text = comment.text.trim();
        if !text.is_empty() {
            lines.push(format!("- `{}:{}`: {}", comment.path, comment.line, text));
        }
    }
    let locale = crate::i18n::locale_from_app(app);
    if lines.is_empty() {
        return Err(crate::i18n::text(locale, "commandsExt.delivery.returnReasonRequired").to_string());
    }
    let body = crate::i18n::format(
        locale,
        "commandsExt.delivery.reviewReturnedNote",
        &[("id", &item.id), ("title", &item.title), ("comments", &lines.join("\n"))],
    );
    if item.column.as_deref() != Some("In progress") {
        db.advance_card(args.project_id, &item.id, "In progress")
            .map_err(|e| e.to_string())?;
    }
    let _ = db.add_card_activity(args.project_id, &item.id, &body);
    let _ = crate::orchestrator::emit_backlog_changed(app, args.project_id);

    let author = crate::agents::Agent::from_stored(&item.who)
        .unwrap_or_else(crate::agents::Agent::argo);
    let app_clone = app.clone();
    let item_id = item.id.clone();
    let project_id = args.project_id;
    let prompt = body.clone();
    tauri::async_runtime::spawn(async move {
        let state = app_clone.state::<AppState>();
        let ctx = crate::state::RequestContext::new(None, Some(item_id), None);
        let _ = crate::orchestrator::handle_request_from(
            &app_clone,
            &state,
            &prompt,
            crate::events::Speaker::User,
            author,
            project_id,
            ctx,
        )
        .await;
    });
    Ok(body)
}

pub(crate) fn accept_card_review_exec(app: &AppHandle, args: CardIdActionArgs) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    db.close_card(args.project_id, &args.item_id, "usuario")
        .map_err(|e| e.to_string())?;
    let locale = crate::i18n::locale_from_app(app);
    let _ = db.add_card_activity(
        args.project_id,
        &args.item_id,
        &crate::i18n::format(
            locale,
            "commandsExt.delivery.reviewAcceptedNote",
            &[("id", &args.item_id)],
        ),
    );
    crate::orchestrator::schedule_done_cleanup(app, args.project_id, &args.item_id);
    let _ = crate::orchestrator::emit_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn open_card_pr_exec(
    app: &AppHandle,
    args: CardIdActionArgs,
) -> Result<crate::orchestrator::pr_watch::PrStatusReport, String> {
    crate::orchestrator::pr_watch::open_card_pr(app, args.project_id, &args.item_id)
}

pub(crate) fn check_card_pr_exec(
    app: &AppHandle,
    args: CardIdActionArgs,
) -> Result<crate::orchestrator::pr_watch::PrStatusReport, String> {
    crate::orchestrator::pr_watch::check_card_pr(app, args.project_id, &args.item_id)
}

pub(crate) fn get_card_git_status_exec(
    app: &AppHandle,
    args: CardIdActionArgs,
) -> Result<crate::orchestrator::pr_watch::CardGitStatus, String> {
    crate::orchestrator::pr_watch::card_git_status(app, args.project_id, &args.item_id)
}

#[tauri::command]
pub async fn get_card_diff(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    scope: Option<crate::orchestrator::card_diff::DiffScope>,
) -> Result<crate::orchestrator::card_diff::CardDiffReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        get_card_diff_exec(
            &app,
            GetCardDiffArgs {
                project_id,
                item_id,
                scope: scope.unwrap_or_default(),
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao calcular diff do card: {error}"))?
}

#[tauri::command]
pub async fn return_card_with_comments(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    comments: Vec<DiffLineComment>,
    summary: Option<String>,
) -> Result<String, String> {
    return_card_with_comments_exec(
        &app,
        ReturnCardWithCommentsArgs {
            project_id,
            item_id,
            comments,
            summary,
        },
    )
}

#[tauri::command]
pub async fn accept_card_review(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<(), String> {
    accept_card_review_exec(&app, CardIdActionArgs { project_id, item_id })
}

#[tauri::command]
pub async fn open_card_pr(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<crate::orchestrator::pr_watch::PrStatusReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        open_card_pr_exec(&app, CardIdActionArgs { project_id, item_id })
    })
    .await
    .map_err(|error| format!("Falha interna ao abrir PR: {error}"))?
}

#[tauri::command]
pub async fn check_card_pr(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<crate::orchestrator::pr_watch::PrStatusReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        check_card_pr_exec(&app, CardIdActionArgs { project_id, item_id })
    })
    .await
    .map_err(|error| format!("Falha interna ao consultar PR: {error}"))?
}

#[tauri::command]
pub async fn get_card_git_status(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<crate::orchestrator::pr_watch::CardGitStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        get_card_git_status_exec(&app, CardIdActionArgs { project_id, item_id })
    })
    .await
    .map_err(|error| format!("Falha interna ao consultar estado git do card: {error}"))?
}

#[tauri::command]
pub async fn run_project_checks(
    app: AppHandle,
    project_id: i64,
    card_id: Option<String>,
) -> Result<crate::orchestrator::verification_gate::GateReport, String> {
    crate::orchestrator::verification_gate::run_for_project(
        &app,
        project_id,
        card_id.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn diff_turn_checkpoints(
    app: AppHandle,
    project_id: i64,
    from_ref: String,
    to_ref: Option<String>,
    card_id: Option<String>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        diff_turn_checkpoints_exec(
            &app,
            DiffTurnCheckpointsArgs {
                project_id,
                from_ref,
                to_ref,
                card_id,
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao calcular diff dos checkpoints: {error}"))?
}
