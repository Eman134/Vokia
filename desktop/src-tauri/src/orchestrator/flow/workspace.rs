use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::attachments;
use crate::db::{Db, DbError, DbState, OrchestrationSnapshot, ProjectCardSettings, ThreadScope};
use crate::i18n::{self, locale_from_app};
use crate::orchestration::worktree_policy::{leader_limit, policy_for_card, should_use};
use crate::projects::worktree;
use crate::state::{AppState, RequestContext};

use super::super::emit::emit_backlog_changed;
use super::super::error::FlowError;
use super::super::project_context::load_project;
use super::lifecycle::load_orchestration;
use super::chosen_worktree::{chosen_worktree, scope_of};
use super::worktree_context::{resolve_worktree_context, ResolvedWorktree};

const QUICK_RUN_PREFIX: &str = "quick-";

// Card que ainda não tem worktree e cujo líder já usa o máximo dele: o pedido espera.
pub(super) struct WorktreeWait {
    pub(super) leader: String,
    pub(super) item_id: String,
    pub(super) max: i64,
}

pub(super) fn attachments_dir(app: &AppHandle, project_id: i64) -> Result<PathBuf, FlowError> {
    let data_dir = app.path().app_data_dir().map_err(FlowError::ArchivePath)?;
    attachments::project_dir(&data_dir, project_id).map_err(FlowError::AttachmentsDir)
}

fn worktrees_root(app: &AppHandle, project_id: i64) -> Result<PathBuf, FlowError> {
    Ok(worktree::project_worktrees_dir(
        &app.path().app_data_dir().map_err(FlowError::ArchivePath)?,
        project_id,
    ))
}

fn resolve_for_item(
    state: &AppState,
    db: Option<&Db>,
    project_id: i64,
    item_id: &str,
    root: &Path,
    is_parallel: bool,
    batch_id: Option<u64>,
) -> Result<ResolvedWorktree, FlowError> {
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    resolve_worktree_context(db, &flow, project_id, item_id, root, is_parallel, batch_id)
}

// Sem configuração, o projeto segue a política do mapa; com ela, o padrão do projeto vale para todo card sem escolha própria.
fn project_card_settings(app: &AppHandle, project_id: i64) -> ProjectCardSettings {
    app.state::<DbState>()
        .db()
        .and_then(|db| db.card_settings(project_id).ok())
        .unwrap_or_default()
}

// O modo Econômico pode trocar a política de worktree do mapa enquanto estiver ativo.
fn wants_worktree(
    app: &AppHandle,
    snapshot: &OrchestrationSnapshot,
    resolved: &ResolvedWorktree,
    card_settings: &ProjectCardSettings,
) -> bool {
    let policy = app
        .state::<AppState>()
        .economy
        .worktree_policy(&snapshot.settings.worktree_policy);
    let mode = resolved
        .workspace_mode
        .as_deref()
        .or(card_settings.default_workspace_mode.as_deref());
    should_use(
        policy_for_card(mode, &policy),
        &resolved.context,
        Some(&resolved.target_item_id),
    )
}

pub(super) fn worktree_wait(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    context: &RequestContext,
) -> Result<Option<WorktreeWait>, FlowError> {
    let Some(item_id) = context.item_id.as_deref() else {
        return Ok(None);
    };
    if chosen_worktree(app, scope_of(project_id, context)).is_some() {
        return Ok(None);
    }
    let Some(snapshot) = load_orchestration(app)? else {
        return Ok(None);
    };
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Ok(None);
    };
    let root = worktrees_root(app, project_id)?;
    let resolved = resolve_for_item(state, Some(db), project_id, item_id, &root, context.parallel, context.batch)?;
    let card_settings = project_card_settings(app, project_id);
    if resolved.target_card.is_none() || !wants_worktree(app, &snapshot, &resolved, &card_settings) {
        return Ok(None);
    }
    let project = load_project(app, project_id)?;
    if !Path::new(&project.path).ancestors().any(|p| p.join(".git").exists()) {
        return Ok(None);
    }
    let Some(target_card) = resolved.target_card else {
        return Ok(None);
    };
    if target_card.worktree_path.is_some() {
        return Ok(None);
    }
    let Some(max) = leader_limit(&snapshot, &target_card.who) else {
        return Ok(None);
    };
    let in_use = db
        .count_team_worktrees(&target_card.who)
        .map_err(FlowError::Orchestration)?;
    Ok((in_use >= max).then(|| WorktreeWait {
        leader: target_card.who,
        item_id: resolved.target_item_id,
        max,
    }))
}

fn quick_run_dir(app: &AppHandle, project_id: i64, item: &str, project_dir: &Path) -> PathBuf {
    app.state::<DbState>()
        .db()
        .and_then(|db| db.get_quick_run(project_id, item).ok().flatten())
        .and_then(|quick_run| quick_run.worktree_path)
        .filter(|path| !path.trim().is_empty())
        .map_or_else(|| project_dir.to_path_buf(), PathBuf::from)
}

fn record_card_activity(app: &AppHandle, project_id: i64, item: &str, text: &str) {
    if let Ok(db) = app.state::<DbState>().require() {
        let _ = db.add_card_activity(project_id, item, text);
    }
}

// O worktree escolhido na conversa vale primeiro; depois, o do card quando a política manda; sem card, a pasta do projeto.
#[allow(clippy::too_many_arguments)]
pub(super) async fn working_dir(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    snapshot: Option<&OrchestrationSnapshot>,
    project_dir: &Path,
    is_parallel: bool,
    batch_id: Option<u64>,
) -> Result<PathBuf, FlowError> {
    if let Some(item) = item_id.filter(|item| item.starts_with(QUICK_RUN_PREFIX)) {
        return Ok(quick_run_dir(app, project_id, item, project_dir));
    }
    if let Some(chosen) = chosen_worktree(app, ThreadScope { project_id, item_id, channel_id }) {
        return Ok(chosen);
    }
    let (Some(snapshot), Some(item)) = (snapshot, item_id) else {
        return Ok(project_dir.to_path_buf());
    };
    let root = worktrees_root(app, project_id)?;
    let db_state = app.state::<DbState>();
    let db = db_state.db();
    let resolved = resolve_for_item(state, db, project_id, item, &root, is_parallel, batch_id)?;
    let card_settings = project_card_settings(app, project_id);
    if !wants_worktree(app, snapshot, &resolved, &card_settings) {
        return Ok(project_dir.to_path_buf());
    }
    if !worktree::can_branch(project_dir).await {
        if worktree::is_git_repo(project_dir).await {
            let text = i18n::text(locale_from_app(app), "orchestrator.worktreeWithoutCommits");
            record_card_activity(app, project_id, item, text);
        }
        return Ok(project_dir.to_path_buf());
    }
    let project = load_project(app, project_id)?;
    let accelerate = worktree::WorktreeAccelerate {
        copy_paths: project.worktree_copy_paths.clone(),
        cache_node: project.worktree_cache_node,
        cache_rust: project.worktree_cache_rust,
    };
    let worktree = worktree::ensure_with_options(
        project_dir,
        &root,
        &resolved.target_item_id,
        project.setup_command.as_deref(),
        &accelerate,
        card_settings.default_base_ref.as_deref(),
    )
    .await
    .map_err(|error| {
        let text = i18n::format(
            locale_from_app(app),
            "orchestrator.worktreePrepareFailed",
            &[("error", &error.to_string())],
        );
        record_card_activity(app, project_id, item, &text);
        FlowError::Worktree(error)
    })?;
    if let Some(db) = db {
        let path = worktree.path.to_string_lossy();
        match db.set_item_worktree(project_id, &resolved.target_item_id, Some(path.as_ref()), Some(&worktree.branch)) {
            Ok(()) => {
                let _ = emit_backlog_changed(app, project_id);
            }
            Err(DbError::BacklogItemNotFound(_)) => {}
            Err(error) => return Err(FlowError::Orchestration(error)),
        }
    }
    Ok(worktree.path)
}
