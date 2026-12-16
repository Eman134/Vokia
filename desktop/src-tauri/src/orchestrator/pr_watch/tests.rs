use super::gh_json::parse_gh_pr_json;
use super::model::{CiStatus, PrState};
use crate::i18n::Locale;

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
