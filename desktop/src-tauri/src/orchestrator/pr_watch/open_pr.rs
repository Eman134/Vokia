use tauri::{AppHandle, Manager};

use super::gh::{check_gh_ready, run_bin, work_dir};
use super::model::PrStatusReport;
use crate::db::{BacklogItem, DbState, GitRefLinkInput};
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator::emit::emit_backlog_changed;
use crate::projects::issue_tracker::IssueRef;

fn pr_body(locale: Locale, item: &BacklogItem) -> String {
    let mut body = String::new();
    let sections = [
        ("orchestrator.prWatch.bodyPlan", item.plan.as_deref()),
        (
            "orchestrator.prWatch.bodyContext",
            item.description.as_deref(),
        ),
    ];
    for (heading_key, text) in sections {
        if let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) {
            body.push_str(&format!("{}\n{text}\n\n", i18n::text(locale, heading_key)));
        }
    }
    let closing: Vec<String> = item
        .links
        .iter()
        .filter_map(IssueRef::from_link)
        .map(|issue| issue.pr_closing_line())
        .collect();
    if !closing.is_empty() {
        body.push_str(&format!(
            "{}\n{}\n\n",
            i18n::text(locale, "orchestrator.prWatch.bodyIssues"),
            closing.join("\n")
        ));
    }
    body.push_str(&i18n::format(
        locale,
        "orchestrator.prWatch.bodyCard",
        &[("id", &item.id)],
    ));
    body
}

pub fn open_card_pr(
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
        return Err(reason.unwrap_or_else(|| {
            i18n::text(locale, "orchestrator.prWatch.ghUnavailable").to_string()
        }));
    }
    let branch = item
        .branch
        .clone()
        .filter(|b| !b.trim().is_empty())
        .ok_or_else(|| i18n::text(locale, "orchestrator.prWatch.noBranch").to_string())?;

    run_bin(locale, &dir, "git", &["push", "-u", "origin", &branch])?;
    let body = pr_body(locale, &item);
    let pr_url = run_bin(
        locale,
        &dir,
        "gh",
        &[
            "pr",
            "create",
            "--head",
            &branch,
            "--title",
            &item.title,
            "--body",
            &body,
        ],
    )?
    .trim()
    .to_string();

    let pr_number = pr_url
        .rsplit('/')
        .next()
        .and_then(|s| s.parse::<u64>().ok());
    let ref_id = pr_number
        .map(|n| n.to_string())
        .unwrap_or_else(|| pr_url.clone());
    let _ = db.link_git_ref(
        project_id,
        &item.id,
        &GitRefLinkInput {
            kind: "pr".to_string(),
            ref_id: ref_id.clone(),
            label: Some(i18n::format(
                locale,
                "orchestrator.prWatch.prLabel",
                &[("id", &ref_id)],
            )),
            url: Some(pr_url.clone()),
        },
    );
    let _ = db.add_card_activity(
        project_id,
        &item.id,
        &i18n::format(
            locale,
            "orchestrator.prWatch.openedNote",
            &[("url", &pr_url)],
        ),
    );
    let _ = emit_backlog_changed(app, project_id);

    let report = PrStatusReport::just_opened(pr_number, pr_url);
    report.remember(project_id, &item.id);
    Ok(report)
}
