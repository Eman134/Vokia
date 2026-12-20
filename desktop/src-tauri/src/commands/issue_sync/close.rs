use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator::emit_backlog_changed;
use crate::projects::issue_tracker::{self, IssueRef};

use super::load_tracking;

// Chamado quando o card vai para Done: só age se o projeto permitir fechar as issues ligadas ao card.
pub(crate) fn schedule_issue_close(app: &AppHandle, project_id: i64, item_id: &str) {
    let app = app.clone();
    let item_id = item_id.to_string();
    tauri::async_runtime::spawn(async move {
        close_linked_issues(&app, project_id, &item_id).await;
    });
}

async fn close_linked_issues(app: &AppHandle, project_id: i64, item_id: &str) {
    let Ok(tracking) = load_tracking(app, project_id) else {
        return;
    };
    if !tracking.settings.close_issues_on_done {
        return;
    }
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return;
    };
    let Ok(card) = db.read_card(project_id, item_id) else {
        return;
    };
    let issues: Vec<IssueRef> = card.links.iter().filter_map(IssueRef::from_link).collect();
    if issues.is_empty() {
        return;
    }
    let locale = locale_from_app(app);
    let comment = i18n::format(locale, "issueSync.closeComment", &[("id", &card.id), ("title", &card.title)]);
    for issue in issues {
        let note = match issue_tracker::close_with_comment(&issue, &tracking.project_dir, &comment).await {
            Ok(true) => note(locale, "issueSync.activity.closed", &issue),
            Ok(false) => note(locale, "issueSync.activity.alreadyClosed", &issue),
            Err(error) => i18n::format(
                locale,
                "issueSync.activity.closeFailed",
                &[("issue", &issue.key), ("error", &error.localized(locale))],
            ),
        };
        let _ = db.add_card_activity(project_id, item_id, &note);
    }
    let _ = emit_backlog_changed(app, project_id);
}

fn note(locale: Locale, key: &str, issue: &IssueRef) -> String {
    i18n::format(locale, key, &[("issue", &issue.key), ("url", &issue.url)])
}
