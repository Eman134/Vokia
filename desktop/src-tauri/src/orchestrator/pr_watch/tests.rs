use super::gh_json::parse_gh_pr_json;
use super::answers::{apply_answer, is_pr_decision, ARCHIVE_OPTION, REOPEN_OPTION};
use super::model::{CiStatus, PrState, PrStatusReport};
use super::transitions::handle_pr_transitions;
use crate::db::{BacklogItem, DbState, NewProject};
use crate::i18n::{self, Locale};
use crate::mcp::support::{build_app, run};
use crate::state::{AppState, PendingDecision};
use serde_json::json;
use tauri::Manager;

#[test]
fn parses_gh_pr_json_states_and_ci() {
    let failed_json = r#"{
        "number": 42,
        "url": "https://github.com/org/repo/pull/42",
        "state": "OPEN",
        "mergeable": "CONFLICTING",
        "statusCheckRollup": [
            {"name": "typecheck", "status": "COMPLETED", "conclusion": "FAILURE"},
            {"name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS"}
        ],
        "comments": [{"id": "1"}],
        "reviews": []
    }"#;
    let report = parse_gh_pr_json(Locale::EnUs, failed_json).unwrap();
    assert_eq!(report.pr_number, Some(42));
    assert_eq!(report.pr_state, Some(PrState::Open));
    assert_eq!(report.ci_status, CiStatus::Failed);
    assert_eq!(report.ci_summary.as_deref(), Some("Failed: typecheck"));
    assert!(report.has_conflicts);
    assert_eq!(report.review_comments_count, 1);

    let merged_json = r#"{
        "number": 43,
        "url": "https://github.com/org/repo/pull/43",
        "state": "MERGED",
        "mergeable": "MERGEABLE",
        "statusCheckRollup": [
            {"name": "ci", "status": "COMPLETED", "conclusion": "SUCCESS"}
        ],
        "comments": [],
        "reviews": []
    }"#;
    let merged = parse_gh_pr_json(Locale::PtBr, merged_json).unwrap();
    assert_eq!(merged.pr_state, Some(PrState::Merged));
    assert_eq!(merged.ci_status, CiStatus::Passed);
    assert_eq!(merged.ci_summary.as_deref(), Some("1 check(s) aprovados"));
    assert!(!merged.has_conflicts);
}

#[test]
fn running_checks_and_changes_requested_reviews_are_counted() {
    let json = r#"{
        "number": 7, "url": "u", "state": "OPEN",
        "statusCheckRollup": [
            {"name": "a", "status": "IN_PROGRESS"},
            {"name": "b", "status": "QUEUED"}
        ],
        "comments": [],
        "reviews": [{"state": "CHANGES_REQUESTED"}, {"state": "APPROVED", "body": "  "}, {"state": "COMMENTED", "body": "ok"}]
    }"#;
    let report = parse_gh_pr_json(Locale::EnUs, json).unwrap();
    assert_eq!(report.ci_status, CiStatus::Running);
    assert_eq!(report.ci_summary.as_deref(), Some("2 check(s) running"));
    assert_eq!(report.review_comments_count, 2);
}

#[test]
fn invalid_json_reports_a_localized_error() {
    let error = parse_gh_pr_json(Locale::EnUs, "not json").unwrap_err();
    assert!(error.starts_with("Invalid JSON from gh pr view"), "{error}");
}

struct WatchedCard {
    app: tauri::App,
    dir: std::path::PathBuf,
    project: i64,
    item: BacklogItem,
}

impl Drop for WatchedCard {
    fn drop(&mut self) {
        crate::mcp::support::remove_app_data(&self.app);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl WatchedCard {
    fn new(name: &str) -> Self {
        let dir = crate::test_dirs::temp_dir().join(format!("vokia-pr-watch-{name}-{}", std::process::id()));
        let app = build_app(&dir);
        let handle = app.handle();
        let state = handle.state::<DbState>();
        let db = state.require().unwrap();
        let project = db
            .insert_project(&NewProject {
                name,
                symbol: "folder",
                description: "",
                path: &dir.join("projeto").to_string_lossy(),
                origin_kind: "folder",
                origin_repo: None,
            })
            .unwrap()
            .id;
        let request = json!({ "title": "Card com PR", "description": "x", "origin": "usuario" });
        let created = run(crate::commands::dispatcher::dispatch_for_project(
            handle,
            None,
            Some(project),
            None,
            "create_backlog_item",
            json!({ "projectId": project, "request": request }),
        ))
        .unwrap()
        .unwrap();
        let id = created["id"].as_str().unwrap();
        run(crate::commands::dispatcher::dispatch_for_project(
            handle,
            None,
            Some(project),
            None,
            "link_git_ref",
            json!({ "projectId": project, "itemId": id, "kind": "pr", "refId": "42", "url": "https://github.com/o/r/pull/42" }),
        ))
        .unwrap()
        .unwrap();
        let item = db.read_card(project, id).unwrap();
        Self { app, dir, project, item }
    }

    fn db_state(&self) -> tauri::State<'_, DbState> {
        self.app.state::<DbState>()
    }

    fn closed(&self) -> PrStatusReport {
        PrStatusReport {
            pr_state: Some(PrState::Closed),
            ..PrStatusReport::just_opened(Some(42), "https://github.com/o/r/pull/42".to_string())
        }
    }

    fn observe(&self, report: &PrStatusReport) {
        handle_pr_transitions(self.app.handle(), self.project, &self.item, report);
    }

    fn take_decisions(&self) -> Vec<PendingDecision> {
        self.app.state::<AppState>().decisions.lock().unwrap().drain().map(|(_, open)| open).collect()
    }

    fn answer(&self, decision: &PendingDecision, key: &str) -> Result<bool, crate::orchestrator::FlowError> {
        let state = self.app.state::<AppState>();
        run(apply_answer(self.app.handle(), &state, decision, i18n::text(Locale::EnUs, key)))
    }
}

#[test]
fn pr_fechado_pergunta_uma_vez_mesmo_depois_de_a_decisao_sair_da_tela() {
    let card = WatchedCard::new("uma-vez");
    card.observe(&card.closed());
    assert_eq!(card.take_decisions().len(), 1);
    card.observe(&card.closed());
    assert!(card.take_decisions().is_empty(), "a mesma situação não pergunta de novo");

    let open = PrStatusReport::just_opened(Some(42), String::new());
    card.observe(&open);
    card.observe(&card.closed());
    assert_eq!(card.take_decisions().len(), 1, "reaberto e fechado outra vez é situação nova");
}

#[test]
fn arquivar_pela_decisao_tira_o_card_do_quadro() {
    let card = WatchedCard::new("arquivar");
    card.observe(&card.closed());
    let decision = card.take_decisions().remove(0);
    assert!(is_pr_decision(&decision.request));
    assert!(card.answer(&decision, ARCHIVE_OPTION).unwrap());
    let state = card.db_state();
    let db = state.require().unwrap();
    assert!(db.active_card(card.project, &card.item.id).unwrap().is_none());
    assert!(db.read_card(card.project, &card.item.id).is_ok(), "o card fica no arquivo");
    assert_eq!(db.pr_reaction(card.project, &card.item.id).unwrap(), None);
}

#[test]
fn reabrir_pela_decisao_desvincula_o_pr_fechado() {
    let card = WatchedCard::new("reabrir");
    card.observe(&card.closed());
    let decision = card.take_decisions().remove(0);
    // Sem provedor configurado a retomada do agente pode falhar; o vínculo já saiu antes dela.
    let _ = card.answer(&decision, REOPEN_OPTION);
    let state = card.db_state();
    let db = state.require().unwrap();
    let item = db.active_card(card.project, &card.item.id).unwrap().expect("o card continua no quadro");
    assert!(item.links.is_empty(), "{:?}", item.links);
    assert!(db.cards_with_linked_pr().unwrap().is_empty());
}

#[test]
fn texto_livre_segue_para_o_agente() {
    let card = WatchedCard::new("texto");
    card.observe(&card.closed());
    let decision = card.take_decisions().remove(0);
    let state = card.app.state::<AppState>();
    assert!(!run(apply_answer(card.app.handle(), &state, &decision, "deixa que eu vejo")).unwrap());
}
