use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::state::AppState;

const CHECKPOINT_REF_PREFIX: &str = "refs/vokia/";
const PRE_RESTORE_SEGMENT: &str = "pre-restore";

fn project_repo_dir(app: &AppHandle, project_id: i64) -> Result<PathBuf, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project = db.project(project_id).map_err(|error| error.to_string())?;
    let trimmed = project.path.trim();
    if trimmed.is_empty() {
        return Err(
            i18n::text(locale_from_app(app), "commandsExt.delivery.noLocalFolder").to_string(),
        );
    }
    Ok(PathBuf::from(trimmed))
}

pub(super) fn card_id_from_ref(ref_name: &str) -> Option<String> {
    let suffix = ref_name.trim().strip_prefix(CHECKPOINT_REF_PREFIX)?;
    let (card, _) = suffix.rsplit_once('/')?;
    if card.is_empty() || card == PRE_RESTORE_SEGMENT {
        return None;
    }
    Some(card.to_string())
}

// O worktree do card, quando existe em disco; senão a pasta do projeto.
pub(super) fn card_repo_dir(
    app: &AppHandle,
    project_id: i64,
    card_id: Option<&str>,
) -> Result<PathBuf, String> {
    if let Some(path) = card_id.and_then(|id| card_worktree(app, project_id, id)) {
        return Ok(path);
    }
    project_repo_dir(app, project_id)
}

fn card_worktree(app: &AppHandle, project_id: i64, card_id: &str) -> Option<PathBuf> {
    let card_id = card_id.trim();
    if card_id.is_empty() {
        return None;
    }
    let state = app.state::<DbState>();
    let card = state.require().ok()?.read_card(project_id, card_id).ok()?;
    let path = PathBuf::from(card.worktree_path.as_deref()?.trim());
    (!path.as_os_str().is_empty() && path.is_dir()).then_some(path)
}

pub(super) fn active_agent_on_card(
    app: &AppHandle,
    project_id: i64,
    card_id: Option<&str>,
) -> Option<String> {
    let card_id = card_id.map(str::trim).filter(|s| !s.is_empty())?;
    let state = app.state::<AppState>();
    let flow = state.flow.lock().ok()?;
    flow.running
        .iter()
        .find(|(key, item)| key.project_id == project_id && item.as_str() == card_id)
        .map(|(key, _)| key.agent.to_string())
}
