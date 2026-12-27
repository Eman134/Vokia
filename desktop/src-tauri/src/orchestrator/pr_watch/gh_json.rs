use serde::Deserialize;

use super::model::{CiStatus, PrState, PrStatusReport};
use crate::i18n::{self, Locale};

const DEFAULT_CHECK_NAME: &str = "check";
const CHANGES_REQUESTED: &str = "CHANGES_REQUESTED";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhPrJson {
    number: u64,
    url: String,
    state: String,
    #[serde(default)]
    head_ref_oid: String,
    #[serde(default)]
    mergeable: Option<String>,
    #[serde(default)]
    status_check_rollup: Vec<GhCheckJson>,
    #[serde(default)]
    comments: Vec<serde_json::Value>,
    #[serde(default)]
    reviews: Vec<GhReviewJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhCheckJson {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    context: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    state: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhReviewJson {
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    body: Option<String>,
}

enum CheckOutcome {
    Failed,
    Running,
    Passed,
    Unknown,
}

impl GhCheckJson {
    fn display_name(&self) -> &str {
        self.name
            .as_deref()
            .or(self.context.as_deref())
            .unwrap_or(DEFAULT_CHECK_NAME)
    }

    fn outcome(&self) -> CheckOutcome {
        let conclusion = self.conclusion.as_deref().unwrap_or("");
        let status = self
            .status
            .as_deref()
            .or(self.state.as_deref())
            .unwrap_or("");
        let is =
            |value: &str, wanted: &[&str]| wanted.iter().any(|w| value.eq_ignore_ascii_case(w));
        if is(conclusion, &["FAILURE", "ERROR", "TIMED_OUT"]) || is(status, &["FAILURE", "ERROR"]) {
            CheckOutcome::Failed
        } else if is(status, &["IN_PROGRESS", "QUEUED", "PENDING"]) {
            CheckOutcome::Running
        } else if !conclusion.is_empty() || is(status, &["SUCCESS"]) {
            CheckOutcome::Passed
        } else {
            CheckOutcome::Unknown
        }
    }
}

// Soma os checks do PR e decide o estado do CI: qualquer falha vence, depois execução, depois aprovação.
#[derive(Default)]
struct CheckTally {
    failed: Vec<String>,
    running: usize,
    passed: usize,
}

impl CheckTally {
    fn of(checks: &[GhCheckJson]) -> Self {
        let mut tally = Self::default();
        for check in checks {
            match check.outcome() {
                CheckOutcome::Failed => tally.failed.push(check.display_name().to_string()),
                CheckOutcome::Running => tally.running += 1,
                CheckOutcome::Passed => tally.passed += 1,
                CheckOutcome::Unknown => {}
            }
        }
        tally
    }

    fn status(&self, locale: Locale) -> (CiStatus, Option<String>) {
        if !self.failed.is_empty() {
            let names = self.failed.join(", ");
            (
                CiStatus::Failed,
                Some(i18n::format(
                    locale,
                    "orchestrator.prWatch.ciFailedIn",
                    &[("names", &names)],
                )),
            )
        } else if self.running > 0 {
            (
                CiStatus::Running,
                Some(i18n::format(
                    locale,
                    "orchestrator.prWatch.ciRunning",
                    &[("count", &self.running.to_string())],
                )),
            )
        } else if self.passed > 0 {
            (
                CiStatus::Passed,
                Some(i18n::format(
                    locale,
                    "orchestrator.prWatch.ciPassed",
                    &[("count", &self.passed.to_string())],
                )),
            )
        } else {
            (CiStatus::None, None)
        }
    }
}

fn review_comments_count(pr: &GhPrJson) -> usize {
    let reviews = pr.reviews.iter().filter(|review| {
        review.state.as_deref() == Some(CHANGES_REQUESTED)
            || review
                .body
                .as_deref()
                .is_some_and(|body| !body.trim().is_empty())
    });
    pr.comments.len() + reviews.count()
}

pub(crate) fn parse_gh_pr_json(locale: Locale, raw: &str) -> Result<PrStatusReport, String> {
    let parsed: GhPrJson = serde_json::from_str(raw).map_err(|e| {
        i18n::format(
            locale,
            "orchestrator.prWatch.invalidJson",
            &[("error", &e.to_string())],
        )
    })?;
    let pr_state = match parsed.state.to_uppercase().as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ => PrState::Open,
    };
    let has_conflicts = parsed
        .mergeable
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("CONFLICTING"));
    let (ci_status, ci_summary) = CheckTally::of(&parsed.status_check_rollup).status(locale);
    let review_comments_count = review_comments_count(&parsed);

    Ok(PrStatusReport {
        gh_available: true,
        gh_authenticated: true,
        gh_reason: None,
        pr_number: Some(parsed.number),
        pr_url: Some(parsed.url),
        pr_state: Some(pr_state),
        head_sha: parsed.head_ref_oid,
        ci_status,
        ci_summary,
        has_conflicts,
        review_comments_count,
    })
}
