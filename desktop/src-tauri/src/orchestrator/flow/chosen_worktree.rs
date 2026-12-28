use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::db::{DbState, ThreadScope};
use crate::projects::worktree::{canonical, list_worktrees};
use crate::state::RequestContext;

use super::super::error::FlowError;

// Só um worktree do próprio projeto pode receber o turno: o caminho vem do chamador.
pub(crate) async fn is_project_worktree(project_dir: &Path, path: &str) -> Result<bool, FlowError> {
    let wanted = canonical(Path::new(path));
    let listed = list_worktrees(project_dir).await.map_err(FlowError::Worktree)?;
    Ok(listed.iter().any(|entry| canonical(Path::new(&entry.path)) == wanted))
}

// Pedido sem a escolha (delegação, barra, retomada) mantém a da conversa.
pub(super) fn remember_choice(app: &AppHandle, project_id: i64, context: &RequestContext) -> Result<(), FlowError> {
    let Some(path) = context.worktree_path.as_deref() else {
        return Ok(());
    };
    app.state::<DbState>().require()?.set_thread_worktree(scope_of(project_id, context), path)?;
    Ok(())
}

pub(super) fn changes_choice(app: &AppHandle, project_id: i64, context: &RequestContext) -> bool {
    context.worktree_path.as_deref().is_some_and(|wanted| {
        let known = chosen_worktree(app, scope_of(project_id, context));
        known.as_deref() != (!wanted.is_empty()).then(|| Path::new(wanted))
    })
}

// Worktree apagado depois da escolha: a conversa volta para a pasta padrão.
pub(super) fn chosen_worktree(app: &AppHandle, scope: ThreadScope<'_>) -> Option<PathBuf> {
    let db_state = app.state::<DbState>();
    let db = db_state.db()?;
    let path = PathBuf::from(db.thread_worktree(scope).ok()??);
    if path.is_dir() {
        return Some(path);
    }
    if let Err(error) = db.set_thread_worktree(scope, "") {
        eprintln!("falha ao esquecer o worktree apagado: {error:?}");
    }
    None
}

pub(super) fn scope_of(project_id: i64, context: &RequestContext) -> ThreadScope<'_> {
    ThreadScope { project_id, item_id: context.item_id.as_deref(), channel_id: context.channel_id }
}
