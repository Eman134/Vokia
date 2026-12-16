use tauri::{AppHandle, Manager};

use super::model::{CiStatus, PrState, PrStatusReport};
use crate::agents::Agent;
use crate::db::{BacklogItem, Db, DbState};
use crate::events::{AgentState, DecisionKind, Speaker};
use crate::i18n::{self, locale_from_app, Locale};
use crate::mcp::SlotDecision;
use crate::orchestrator::emit::{emit_backlog_changed, emit_state};
use crate::orchestrator::flow::{handle_request_from, report_failure, schedule_done_cleanup};
use crate::orchestrator::turns::open_decision;
use crate::state::{AppState, RequestContext};

const LOG_TAIL_CHARS: usize = 1_500;
const DEFAULT_MAX_ATTEMPTS: i64 = 3;
const DONE_COLUMN: &str = "Done";
const AUTOMATIC_ACTOR: &str = "automatico";

struct PrTransition<'a> {
    app: &'a AppHandle,
    state: &'a AppState,
    db: &'a Db,
    locale: Locale,
    project_id: i64,
    item: &'a BacklogItem,
    report: &'a PrStatusReport,
    leader: Agent,
}

impl PrTransition<'_> {
    fn text(&self, key: &str) -> String {
        i18n::text(self.locale, key).to_string()
    }

    fn manual_decision(&self, title: String, detail: String, options: Vec<String>) {
        let _ = open_decision(
            self.app,
            self.state,
            &self.leader,
            self.project_id,
            Some(&self.item.id),
            &self.item.title,
            SlotDecision {
                kind: DecisionKind::AcaoManual,
                title,
                detail,
                options,
                questions: Vec::new(),
            },
        );
    }

    fn on_merged(&self) {
        if self.item.column.as_deref() == Some(DONE_COLUMN) {
            return;
        }
        let number = self.report.pr_number.unwrap_or(0).to_string();
        let _ = self
            .db
            .close_card(self.project_id, &self.item.id, AUTOMATIC_ACTOR);
        let note = i18n::format(
            self.locale,
            "orchestrator.prWatch.mergedNote",
            &[("number", &number)],
        );
        let _ = self
            .db
            .add_card_activity(self.project_id, &self.item.id, &note);
        schedule_done_cleanup(self.app, self.project_id, &self.item.id);
        let _ = emit_backlog_changed(self.app, self.project_id);
    }

    fn on_closed_without_merge(&self) {
        let detail = i18n::format(
            self.locale,
            "orchestrator.prWatch.closedDetail",
            &[("id", &self.item.id)],
        );
        self.manual_decision(
            self.text("orchestrator.prWatch.closedTitle"),
            detail,
            vec![
                self.text("orchestrator.prWatch.closedReopen"),
                self.text("orchestrator.prWatch.closedArchive"),
            ],
        );
    }

    fn needs_attention(&self) -> bool {
        self.report.ci_status == CiStatus::Failed || self.report.has_conflicts
    }

    fn on_ci_or_conflict(&self) {
        if self
            .db
            .is_agent_paused(self.project_id, &self.leader)
            .unwrap_or(false)
        {
            return;
        }
        let max_attempts = self
            .db
            .project(self.project_id)
            .map(|p| p.verification_max_attempts)
            .unwrap_or(DEFAULT_MAX_ATTEMPTS)
            .max(1);
        if self.item.auto_attempts + 1 >= max_attempts {
            self.escalate_to_user();
        } else {
            self.ask_agent_to_fix();
        }
    }

    fn escalate_to_user(&self) {
        let detail = self
            .report
            .ci_summary
            .clone()
            .unwrap_or_else(|| self.text("orchestrator.prWatch.conflictDetail"));
        self.manual_decision(
            self.text("orchestrator.prWatch.ciConflictTitle"),
            detail,
            vec![self.text("orchestrator.prWatch.fixManually")],
        );
        let _ = emit_state(
            self.app,
            self.project_id,
            self.leader.clone(),
            AgentState::Waiting,
            Some(&self.item.id),
        );
    }

    fn ask_agent_to_fix(&self) {
        let _ = self.db.bump_auto_attempts(self.project_id, &self.item.id);
        let detail = self
            .report
            .ci_summary
            .clone()
            .unwrap_or_else(|| self.text("orchestrator.prWatch.mergeConflictDetail"));
        let snippet: String = detail.chars().take(LOG_TAIL_CHARS).collect();
        let prompt = i18n::format(
            self.locale,
            "orchestrator.prWatch.fixPrompt",
            &[
                ("id", &self.item.id),
                ("title", &self.item.title),
                ("snippet", &snippet),
            ],
        );
        let app = self.app.clone();
        let item_id = self.item.id.clone();
        let (leader, project_id) = (self.leader.clone(), self.project_id);
        tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let ctx = RequestContext::new(None, Some(item_id), None);
            let from = Speaker::from(Agent::ember());
            if let Err(err) =
                handle_request_from(&app, &state, &prompt, from, leader, project_id, ctx).await
            {
                let _ = report_failure(&app, project_id, &err);
            }
        });
    }
}

pub(super) fn handle_pr_transitions(
    app: &AppHandle,
    project_id: i64,
    item: &BacklogItem,
    report: &PrStatusReport,
) {
    let db_state = app.state::<DbState>();
    let Ok(db) = db_state.require() else { return };
    let state = app.state::<AppState>();
    let transition = PrTransition {
        app,
        state: &state,
        db,
        locale: locale_from_app(app),
        project_id,
        item,
        report,
        leader: Agent::from_stored(&item.who).unwrap_or_else(Agent::argo),
    };
    match report.pr_state {
        Some(PrState::Merged) => transition.on_merged(),
        Some(PrState::Closed) => transition.on_closed_without_merge(),
        _ if transition.needs_attention() => transition.on_ci_or_conflict(),
        _ => {}
    }
}
