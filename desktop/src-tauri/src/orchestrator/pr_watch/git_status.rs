use std::path::Path;

use tauri::{AppHandle, Manager};

use super::linked::find_linked_pr_ref;
use super::model::{CardGitStatus, CiStatus, PrStatusReport};
use crate::db::DbState;
use crate::orchestrator::card_diff::{compute_card_diff, DiffScope};

pub fn card_git_status(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
) -> Result<CardGitStatus, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let item = db
        .read_card(project_id, item_id)
        .map_err(|e| e.to_string())?;

    let worktree = item
        .worktree_path
        .as_deref()
        .filter(|p| Path::new(p).is_dir());
    let (additions, deletions) = worktree
        .and_then(|wt| compute_card_diff(Path::new(wt), &item.id, DiffScope::Card).ok())
        .map(|report| (report.total_additions, report.total_deletions))
        .unwrap_or((0, 0));

    let linked_pr = find_linked_pr_ref(&item.links);
    let cached = PrStatusReport::cached(project_id, &item.id);
    let pr_number = cached.as_ref().and_then(|c| c.pr_number).or_else(|| {
        linked_pr
            .as_ref()
            .and_then(|(id, _)| id.parse::<u64>().ok())
    });
    let pr_url = cached
        .as_ref()
        .and_then(|c| c.pr_url.clone())
        .or_else(|| linked_pr.and_then(|(_, url)| url));

    Ok(CardGitStatus {
        branch: item.branch,
        additions,
        deletions,
        has_worktree: worktree.is_some(),
        pr_number,
        pr_url,
        pr_state: cached.as_ref().and_then(|c| c.pr_state),
        ci_status: cached.map(|c| c.ci_status).unwrap_or(CiStatus::None),
    })
}
