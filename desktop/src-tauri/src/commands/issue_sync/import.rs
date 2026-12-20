use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, NewCard};
use crate::i18n::{self, locale_from_app};
use crate::projects::issue_tracker::{self, IssueProvider, IssueRef, TrackerIssue};

use super::super::backlog::notify_backlog_changed;
use super::load_tracking;

const IMPORT_ORIGIN: &str = "usuario";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListTrackerIssuesArgs {
    pub project_id: i64,
    pub provider: IssueProvider,
    pub search: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportTrackerIssuesArgs {
    pub project_id: i64,
    pub issues: Vec<TrackerIssue>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackerIssueEntry {
    #[serde(flatten)]
    issue: TrackerIssue,
    card_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportedCard {
    key: String,
    item_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportFailure {
    key: String,
    error: String,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportReport {
    created: Vec<ImportedCard>,
    skipped: Vec<String>,
    failed: Vec<ImportFailure>,
}

// Card que já carrega o link da issue, para a lista marcar o que foi importado e o import não duplicar.
fn imported_cards(app: &AppHandle, project_id: i64) -> Result<HashMap<String, String>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let snapshot = db.list_backlog(project_id).map_err(|error| error.to_string())?;
    let mut cards = HashMap::new();
    for item in snapshot.items {
        for link in &item.links {
            if IssueRef::from_link(link).is_some() {
                cards.entry(link.id.clone()).or_insert_with(|| item.id.clone());
            }
        }
    }
    Ok(cards)
}

pub(crate) async fn list_tracker_issues_exec(
    app: &AppHandle,
    args: ListTrackerIssuesArgs,
) -> Result<Vec<TrackerIssueEntry>, String> {
    let tracking = load_tracking(app, args.project_id)?;
    let issues = issue_tracker::list_open_issues(
        args.provider,
        &tracking.project_dir,
        tracking.settings.linear_team_key.as_deref(),
        args.search.as_deref(),
        args.limit,
    )
    .await
    .map_err(|error| error.localized(locale_from_app(app)))?;
    let imported = imported_cards(app, args.project_id)?;
    Ok(issues
        .into_iter()
        .map(|issue| TrackerIssueEntry {
            card_id: imported.get(&issue.link_id()).cloned(),
            issue,
        })
        .collect())
}

pub(crate) fn import_tracker_issues_exec(
    app: &AppHandle,
    args: ImportTrackerIssuesArgs,
) -> Result<ImportReport, String> {
    let locale = locale_from_app(app);
    let mut imported = imported_cards(app, args.project_id)?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let mut report = ImportReport::default();
    for issue in args.issues {
        let link = issue.link();
        if IssueRef::from_link(&link).is_none() {
            report.failed.push(ImportFailure {
                error: i18n::format(locale, "issueSync.errors.invalidIssue", &[("issue", &issue.key)]),
                key: issue.key,
            });
            continue;
        }
        if imported.contains_key(&link.id) {
            report.skipped.push(issue.key);
            continue;
        }
        let card = NewCard {
            title: issue.title.clone(),
            description: issue.body.clone(),
            origin: IMPORT_ORIGIN.to_string(),
            links: vec![link.clone()],
        };
        match db.create_card(args.project_id, &card) {
            Ok(created) => {
                imported.insert(link.id, created.id.clone());
                report.created.push(ImportedCard {
                    key: issue.key,
                    item_id: created.id,
                });
            }
            Err(error) => report.failed.push(ImportFailure {
                key: issue.key,
                error: error.display(locale),
            }),
        }
    }
    if !report.created.is_empty() {
        notify_backlog_changed(app, args.project_id);
    }
    Ok(report)
}

#[tauri::command]
pub async fn list_tracker_issues(
    app: AppHandle,
    project_id: i64,
    provider: IssueProvider,
    search: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<TrackerIssueEntry>, String> {
    list_tracker_issues_exec(
        &app,
        ListTrackerIssuesArgs {
            project_id,
            provider,
            search,
            limit,
        },
    )
    .await
}

#[tauri::command]
pub fn import_tracker_issues(
    app: AppHandle,
    project_id: i64,
    issues: Vec<TrackerIssue>,
) -> Result<ImportReport, String> {
    import_tracker_issues_exec(&app, ImportTrackerIssuesArgs { project_id, issues })
}
