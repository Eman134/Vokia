use tauri::{AppHandle, Manager};

use super::answers::{ARCHIVE_OPTION, FIX_MANUALLY_OPTION, PR_DECISION_REQUEST, REOPEN_OPTION};
use super::model::{PrState, PrStatusReport, CLOSED_SIGNATURE};
use crate::agents::Agent;
use crate::db::{BacklogItem, Db, DbState};
use crate::events::{AgentState, DecisionKind, Speaker};
use crate::diagnostics::log_warn;
use crate::i18n::{self, locale_from_app, Locale};
use crate::mcp::SlotDecision;
use crate::orchestrator::emit::{emit_backlog_changed, emit_state, now_millis};
use crate::orchestrator::flow::{clear_obsolete_card_wakes, handle_request_from, report_failure, schedule_done_cleanup};
use crate::orchestrator::error::FlowError;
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

    fn has_same_decision_open(&self, title: &str) -> bool {
        self.state.decisions.lock().is_ok_and(|decisions| {
            decisions.values().any(|open| {
                open.project_id == self.project_id
                    && open.item_id.as_deref() == Some(self.item.id.as_str())
                    && open.request == PR_DECISION_REQUEST
                    && open.title == title
            })
        })
    }

    fn manual_decision(&self, title: String, detail: String, options: Vec<String>) -> Result<(), FlowError> {
        if self.has_same_decision_open(&title) {
            return Ok(());
        }
        open_decision(
            self.app,
            self.state,
            &self.leader,
            self.project_id,
            Some(&self.item.id),
            PR_DECISION_REQUEST,
            SlotDecision {
                kind: DecisionKind::AcaoManual,
                title,
                detail,
                options,
                questions: Vec::new(),
            },
        )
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
        clear_obsolete_card_wakes(self.app, self.state, self.project_id, &self.item.id);
        schedule_done_cleanup(self.app, self.project_id, &self.item.id);
        let _ = emit_backlog_changed(self.app, self.project_id);
    }

    fn on_closed_without_merge(&self) -> Result<(), FlowError> {
        let detail = i18n::format(
            self.locale,
            "orchestrator.prWatch.closedDetail",
            &[("id", &self.item.id)],
        );
        self.manual_decision(
            self.text("orchestrator.prWatch.closedTitle"),
            detail,
            vec![
                self.text(REOPEN_OPTION),
                self.text(ARCHIVE_OPTION),
            ],
        )
    }

    // Agente pausado ou já trabalhando no card: a situação é reavaliada na próxima rodada, sem gastar tentativa.
    fn cannot_react_now(&self) -> bool {
        let paused = self.db.is_agent_paused(self.project_id, &self.leader).unwrap_or(false);
        let busy = self
            .state
            .flow
            .lock()
            .is_ok_and(|flow| flow.active_items(self.project_id).contains(&self.item.id.as_str()));
        paused || busy
    }

    fn on_ci_or_conflict(&self) -> Result<(), FlowError> {
        let max_attempts = self
            .db
            .project(self.project_id)
            .map(|p| p.verification_max_attempts)
            .unwrap_or(DEFAULT_MAX_ATTEMPTS)
            .max(1);
        if self.item.auto_attempts + 1 >= max_attempts {
            self.escalate_to_user()
        } else {
            self.ask_agent_to_fix()
        }
    }

    fn escalate_to_user(&self) -> Result<(), FlowError> {
        let detail = self
            .report
            .ci_summary
            .clone()
            .unwrap_or_else(|| self.text("orchestrator.prWatch.conflictDetail"));
        self.manual_decision(
            self.text("orchestrator.prWatch.ciConflictTitle"),
            detail,
            vec![self.text(FIX_MANUALLY_OPTION)],
        )?;
        emit_state(
            self.app,
            self.project_id,
            self.leader.clone(),
            AgentState::Waiting,
            Some(&self.item.id),
        )
    }

    fn ask_agent_to_fix(&self) -> Result<(), FlowError> {
        self.db.bump_auto_attempts(self.project_id, &self.item.id)?;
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
        Ok(())
    }

    // Reage uma vez a cada situação: enquanto o PR continuar igual, as rodadas seguintes não repetem.
    fn react(&self) -> Result<(), FlowError> {
        let last = self.db.pr_reaction(self.project_id, &self.item.id)?;
        let Some(signature) = self.report.reaction_signature() else {
            if last.as_deref() == Some(CLOSED_SIGNATURE) {
                self.db.forget_pr_reaction(self.project_id, &self.item.id)?;
            }
            return Ok(());
        };
        if last.as_deref() == Some(signature.as_str()) {
            return Ok(());
        }
        if self.report.pr_state == Some(PrState::Closed) {
            self.on_closed_without_merge()?;
        } else if self.cannot_react_now() {
            return Ok(());
        } else {
            self.on_ci_or_conflict()?;
        }
        let now = i64::try_from(now_millis()?).unwrap_or(i64::MAX);
        self.db.save_pr_reaction(self.project_id, &self.item.id, &signature, now)?;
        Ok(())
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
    if report.pr_state == Some(PrState::Merged) {
        transition.on_merged();
        return;
    }
    if let Err(error) = transition.react() {
        log_warn!("[pr_watch] reação ao PR de {} falhou: {error}", item.id);
    }
}
