use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::agents::Agent;
use crate::claude::base_command;
use crate::db::{BacklogItem, DbState, NewCard, NewQuickRun, QuickRunRecord};
use crate::orchestrator::{self, emit_backlog_changed, RequestOutcome};
use crate::projects::worktree::{self, WorktreeAccelerate, WorktreeRequest};
use crate::state::{AppState, RequestContext};

use super::backlog::ProjectIdArgs;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QuickRunStartArgs {
    pub project_id: i64,
    pub prompt: String,
    #[serde(default)]
    pub agent: Option<Agent>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "default_true")]
    pub isolate_worktree: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QuickRunActionArgs {
    pub project_id: i64,
    pub quick_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QuickRunStartResult {
    pub quick_run: QuickRunRecord,
    pub outcome: RequestOutcome,
}

fn generate_quick_id() -> String {
    let millis = crate::orchestrator::now_millis().unwrap_or(0);
    format!("quick-{millis}")
}

fn quick_card_title(prompt: &str) -> String {
    let first_line = prompt.lines().next().unwrap_or(prompt).trim();
    let mut chars = first_line.chars();
    let title: String = chars.by_ref().take(72).collect();
    if chars.next().is_some() {
        format!("{title}...")
    } else if title.is_empty() {
        "Quick Run".to_string()
    } else {
        title
    }
}

#[tauri::command]
pub async fn quick_run_start(
    app: AppHandle,
    state: State<'_, AppState>,
    db: State<'_, DbState>,
    args: QuickRunStartArgs,
) -> Result<QuickRunStartResult, String> {
    let prompt = args.prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("Prompt cannot be empty".to_string());
    }
    let db_conn = db.require().map_err(|e| e.to_string())?;
    let project = db_conn
        .project(args.project_id)
        .map_err(|e| e.to_string())?;
    let agent = args.agent.unwrap_or_else(Agent::ember);
    let quick_id = generate_quick_id();

    let mut worktree_path: Option<String> = None;
    let mut branch: Option<String> = None;
    let base_ref: Option<String> = None;

    let project_dir = PathBuf::from(&project.path);
    if args.isolate_worktree && worktree::can_branch(&project_dir).await {
        let worktrees_root = worktree::project_worktrees_dir(
            &app.path().app_data_dir().map_err(|e| e.to_string())?,
            args.project_id,
        );
        let accelerate = WorktreeAccelerate {
            copy_paths: project.worktree_copy_paths.clone(),
            cache_node: project.worktree_cache_node,
            cache_rust: project.worktree_cache_rust,
        };
        let req = WorktreeRequest {
            branch: Some(format!("quick/{quick_id}")),
            base_ref: None,
            pull_request: None,
            existing_branch: false,
            copy_from: None,
        };
        if let Ok(wt) = worktree::create_with_options(
            &project_dir,
            &worktrees_root,
            &quick_id,
            &req,
            project.setup_command.as_deref(),
            &accelerate,
        )
        .await
        {
            worktree_path = Some(wt.path.to_string_lossy().into_owned());
            branch = Some(wt.branch);
        }
    }

    let record = db_conn
        .insert_quick_run(&NewQuickRun {
            id: quick_id.clone(),
            project_id: args.project_id,
            prompt: prompt.clone(),
            agent: agent.as_str().to_string(),
            provider_id: args.provider_id.clone(),
            model: args.model.clone(),
            worktree_path,
            branch,
            base_ref,
        })
        .map_err(|e| e.to_string())?;

    let context = RequestContext {
        item_id: Some(quick_id),
        channel_id: None,
        run_id: None,
        attachments: Vec::new(),
        steer: false,
        user_authored: true,
        ..Default::default()
    };
    let outcome = orchestrator::handle_request(&app, &state, &prompt, agent, args.project_id, context)
        .await
        .map_err(|e| format!("{e:?}"))?;

    Ok(QuickRunStartResult {
        quick_run: record,
        outcome,
    })
}

#[tauri::command]
pub fn quick_run_list(
    db: State<'_, DbState>,
    args: ProjectIdArgs,
) -> Result<Vec<QuickRunRecord>, String> {
    db.require()
        .map_err(|e| e.to_string())?
        .list_quick_runs(args.project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn quick_run_promote(
    app: AppHandle,
    db: State<'_, DbState>,
    args: QuickRunActionArgs,
) -> Result<BacklogItem, String> {
    let db_conn = db.require().map_err(|e| e.to_string())?;
    let qr = db_conn
        .get_quick_run(args.project_id, &args.quick_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Quick run not found".to_string())?;
    let card = db_conn
        .create_card(
            args.project_id,
            &NewCard {
                title: quick_card_title(&qr.prompt),
                description: Some(qr.prompt.clone()),
                origin: "quick_run".to_string(),
                links: Vec::new(),
            },
        )
        .map_err(|e| e.to_string())?;
    if qr.worktree_path.is_some() || qr.branch.is_some() {
        db_conn
            .set_item_worktree(
                args.project_id,
                &card.id,
                qr.worktree_path.as_deref(),
                qr.branch.as_deref(),
            )
            .map_err(|e| e.to_string())?;
    }
    db_conn
        .mark_quick_run_promoted(args.project_id, &args.quick_id, &card.id)
        .map_err(|e| e.to_string())?;
    let _ = emit_backlog_changed(&app, args.project_id);
    Ok(card)
}

#[tauri::command]
pub async fn quick_run_discard(
    db: State<'_, DbState>,
    args: QuickRunActionArgs,
) -> Result<(), String> {
    let db_conn = db.require().map_err(|e| e.to_string())?;
    let qr = db_conn
        .get_quick_run(args.project_id, &args.quick_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Quick run not found".to_string())?;
    let project = db_conn
        .project(args.project_id)
        .map_err(|e| e.to_string())?;
    if let (Some(wt), Some(br)) = (qr.worktree_path.as_deref(), qr.branch.as_deref()) {
        force_remove_worktree(Path::new(&project.path), Path::new(wt), br).await?;
    }
    db_conn
        .update_quick_run_status(args.project_id, &args.quick_id, "discarded")
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn quick_run_merge(
    db: State<'_, DbState>,
    args: QuickRunActionArgs,
) -> Result<(), String> {
    let db_conn = db.require().map_err(|e| e.to_string())?;
    let qr = db_conn
        .get_quick_run(args.project_id, &args.quick_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Quick run not found".to_string())?;
    let project = db_conn
        .project(args.project_id)
        .map_err(|e| e.to_string())?;
    let Some(branch) = qr.branch.as_deref() else {
        db_conn
            .update_quick_run_status(args.project_id, &args.quick_id, "merged")
            .map_err(|e| e.to_string())?;
        return Ok(());
    };
    let git = which::which("git").map_err(|e| e.to_string())?;
    let project_dir = Path::new(&project.path);
    let project_str = project_dir.to_string_lossy().into_owned();

    if let Some(wt_path) = qr.worktree_path.as_deref() {
        let wt_dir = Path::new(wt_path);
        if wt_dir.is_dir() {
            let status = base_command(&git)
                .args(["-C", wt_path, "status", "--porcelain"])
                .output()
                .await
                .map_err(|e| e.to_string())?;
            if !String::from_utf8_lossy(&status.stdout).trim().is_empty() {
                let _ = base_command(&git).args(["-C", wt_path, "add", "-A"]).output().await;
                let _ = base_command(&git)
                    .args(["-C", wt_path, "commit", "-m", &format!("quick-run: {}", qr.id)])
                    .output()
                    .await;
            }
        }
    }

    let merge_out = base_command(&git)
        .args(["-C", &project_str, "merge", "--no-ff", branch, "-m", &format!("Merge quick-run {}", qr.id)])
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if !merge_out.status.success() {
        let stderr = String::from_utf8_lossy(&merge_out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Merge failed".to_string()
        } else {
            stderr
        });
    }

    if let Some(wt_path) = qr.worktree_path.as_deref() {
        let _ = force_remove_worktree(project_dir, Path::new(wt_path), branch).await;
    }
    db_conn
        .update_quick_run_status(args.project_id, &args.quick_id, "merged")
        .map_err(|e| e.to_string())
}

async fn force_remove_worktree(
    project_dir: &Path,
    worktree_path: &Path,
    branch: &str,
) -> Result<(), String> {
    let Ok(git) = which::which("git") else {
        return Ok(());
    };
    let project_str = project_dir.to_string_lossy().into_owned();
    if worktree_path.is_dir() {
        let wt_str = worktree_path.to_string_lossy().into_owned();
        let _ = base_command(&git)
            .args(["-C", &project_str, "worktree", "remove", "--force", &wt_str])
            .output()
            .await;
    }
    let _ = base_command(&git)
        .args(["-C", &project_str, "branch", "-D", branch])
        .output()
        .await;
    Ok(())
}
