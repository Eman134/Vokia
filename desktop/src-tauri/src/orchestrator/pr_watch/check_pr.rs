use tauri::{AppHandle, Manager};

use super::gh::{check_gh_ready, run_bin, work_dir};
use super::gh_json::parse_gh_pr_json;
use super::linked::find_linked_pr_ref;
use super::model::PrStatusReport;
use super::transitions::handle_pr_transitions;
use crate::db::DbState;
use crate::i18n::{self, locale_from_app};

const PR_VIEW_FIELDS: &str = "number,url,state,headRefOid,mergeable,statusCheckRollup,comments,reviews";

pub fn check_card_pr(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
) -> Result<PrStatusReport, String> {
    let locale = locale_from_app(app);
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let project = db.project(project_id).map_err(|e| e.to_string())?;
    let item = db
        .read_card(project_id, item_id)
        .map_err(|e| e.to_string())?;
    let dir = work_dir(&project.path, item.worktree_path.as_deref());
    let (gh_ok, auth_ok, reason) = check_gh_ready(locale, &dir);
    if !gh_ok || !auth_ok {
        return Ok(PrStatusReport::gh_unavailable(gh_ok, auth_ok, reason));
    }
    refresh_card_pr(app, project_id, item_id)
}

// Quem chama já confirmou o `gh` instalado e autenticado.
pub(super) fn refresh_card_pr(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
) -> Result<PrStatusReport, String> {
    let locale = locale_from_app(app);
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let project = db.project(project_id).map_err(|e| e.to_string())?;
    let item = db
        .read_card(project_id, item_id)
        .map_err(|e| e.to_string())?;
    let dir = work_dir(&project.path, item.worktree_path.as_deref());

    let target = find_linked_pr_ref(&item.links)
        .map(|(reference, _)| reference)
        .or_else(|| item.branch.clone())
        .ok_or_else(|| i18n::text(locale, "orchestrator.prWatch.noPrNorBranch").to_string())?;
    let raw = run_bin(
        locale,
        &dir,
        "gh",
        &["pr", "view", &target, "--json", PR_VIEW_FIELDS],
    )?;
    let report = parse_gh_pr_json(locale, &raw)?;
    report.remember(project_id, &item.id);

    handle_pr_transitions(app, project_id, &item, &report);
    Ok(report)
}
