use std::collections::HashSet;
use std::path::Path;

use crate::db::{BacklogItem, Db, DbError};
use crate::orchestration::worktree_policy::{plan_has_parallel_stages, WorktreeContext};
use crate::projects::worktree;
use crate::state::FlowQueue;

use super::super::error::FlowError;

pub(super) struct ResolvedWorktree {
    pub(super) target_item_id: String,
    pub(super) target_card: Option<BacklogItem>,
    // Etapa sem escolha própria herda a do card raiz.
    pub(super) workspace_mode: Option<String>,
    pub(super) context: WorktreeContext,
}

fn resolve_root_card(
    db: &Db,
    project_id: i64,
    item_id: &str,
) -> Result<Option<(BacklogItem, BacklogItem)>, FlowError> {
    let card = match db.read_card(project_id, item_id) {
        Ok(card) => card,
        Err(DbError::BacklogItemNotFound(_) | DbError::ProjectNotFound(_)) => return Ok(None),
        Err(error) => return Err(FlowError::Orchestration(error)),
    };
    let mut root = card.clone();
    let mut seen = HashSet::new();
    seen.insert(root.id.clone());
    while let Some(parent_id) = root.parent.as_deref() {
        if !seen.insert(parent_id.to_string()) {
            break;
        }
        match db.read_card(project_id, parent_id) {
            Ok(parent) => root = parent,
            Err(DbError::BacklogItemNotFound(_) | DbError::ProjectNotFound(_)) => break,
            Err(error) => return Err(FlowError::Orchestration(error)),
        }
    }
    Ok(Some((card, root)))
}

fn resolve_root_id(db: &Db, project_id: i64, item_id: &str) -> Result<String, FlowError> {
    Ok(resolve_root_card(db, project_id, item_id)?
        .map(|(_, root)| root.id)
        .unwrap_or_else(|| item_id.to_string()))
}

fn project_has_other_active_root(
    db: Option<&Db>,
    flow: &FlowQueue,
    project_id: i64,
    current_root_id: &str,
) -> Result<bool, FlowError> {
    for active_item in flow.active_items(project_id) {
        let other_root = match db {
            Some(db) => resolve_root_id(db, project_id, active_item)?,
            None => active_item.to_string(),
        };
        if other_root != current_root_id {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn resolve_worktree_context(
    db: Option<&Db>,
    flow: &FlowQueue,
    project_id: i64,
    item_id: &str,
    worktrees_root: &Path,
    is_parallel: bool,
    batch_id: Option<u64>,
) -> Result<ResolvedWorktree, FlowError> {
    let batch_parallel = batch_id
        .and_then(|id| flow.batches.get(&id))
        .is_some_and(|batch| batch.dispatched.len() > 1 || batch.pending > 1);
    let cards = match db {
        Some(db) => resolve_root_card(db, project_id, item_id)?,
        None => None,
    };
    let Some((card, root)) = cards else {
        return Ok(ResolvedWorktree {
            target_item_id: item_id.to_string(),
            target_card: None,
            workspace_mode: None,
            context: WorktreeContext {
                has_existing_worktree: worktree::worktree_path_for(worktrees_root, item_id).is_dir(),
                project_in_use: project_has_other_active_root(db, flow, project_id, item_id)?,
                parallel_intent: is_parallel || batch_parallel || flow.open_branch_count(project_id, item_id) > 1,
            },
        });
    };
    let deps = match db {
        Some(db) => db
            .plan_dependencies(project_id, &root.id)
            .map_err(FlowError::Orchestration)?,
        None => Vec::new(),
    };
    let plan_parallel = plan_has_parallel_stages(&deps);
    let open_branches_parallel =
        flow.open_branch_count(project_id, &root.id) > 1 || flow.open_branch_count(project_id, &card.id) > 1;
    // Etapa sequencial de plano reutiliza o card raiz para não duplicar worktree nem alternar pasta.
    let target_card = if card.parent.is_some() && !plan_parallel && !is_parallel {
        root.clone()
    } else {
        card
    };
    let target_item_id = target_card.id.clone();
    let has_existing_worktree = target_card
        .worktree_path
        .as_deref()
        .is_some_and(|path| !path.trim().is_empty())
        || worktree::worktree_path_for(worktrees_root, &target_item_id).is_dir();
    let project_in_use = project_has_other_active_root(db, flow, project_id, &root.id)?;
    let parallel_intent = is_parallel || batch_parallel || open_branches_parallel || plan_parallel;
    let workspace_mode = target_card
        .workspace_mode
        .clone()
        .or_else(|| root.workspace_mode.clone());
    Ok(ResolvedWorktree {
        target_item_id,
        target_card: Some(target_card),
        workspace_mode,
        context: WorktreeContext {
            has_existing_worktree,
            project_in_use,
            parallel_intent,
        },
    })
}
