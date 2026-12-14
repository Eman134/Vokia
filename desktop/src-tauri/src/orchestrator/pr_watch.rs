use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{DbState, GitRefLinkInput};
use crate::events::{AgentState, DecisionKind, Speaker};
use crate::mcp::SlotDecision;
use crate::state::{AppState, RequestContext};

use super::card_diff::{compute_card_diff, DiffScope};
use super::emit::{emit_backlog_changed, emit_state};
use super::flow::{handle_request_from, report_failure, schedule_done_cleanup};
use super::turns::open_decision;

const PR_POLL_INTERVAL: Duration = Duration::from_secs(60);
const LOG_TAIL_CHARS: usize = 1_500;

static PR_STATUS_CACHE: LazyLock<Mutex<HashMap<(i64, String), PrStatusReport>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CiStatus {
    None,
    Running,
    Passed,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrStatusReport {
    pub gh_available: bool,
    pub gh_authenticated: bool,
    pub gh_reason: Option<String>,
    pub pr_number: Option<u64>,
    pub pr_url: Option<String>,
    pub pr_state: Option<PrState>,
    pub ci_status: CiStatus,
    pub ci_summary: Option<String>,
    pub has_conflicts: bool,
    pub review_comments_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardGitStatus {
    pub branch: Option<String>,
    pub additions: u32,
    pub deletions: u32,
    pub has_worktree: bool,
    pub pr_number: Option<u64>,
    pub pr_url: Option<String>,
    pub pr_state: Option<PrState>,
    pub ci_status: CiStatus,
}

fn run_bin(dir: &Path, bin: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.current_dir(dir).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::silent_process::CREATE_NO_WINDOW);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("Falha ao executar {bin}: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if msg.is_empty() {
            format!("{bin} {} falhou", args.join(" "))
        } else {
            msg
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn check_gh_ready(dir: &Path) -> (bool, bool, Option<String>) {
    if run_bin(dir, "gh", &["--version"]).is_err() {
        return (false, false, Some("CLI `gh` não encontrada no PATH.".to_string()));
    }
    match run_bin(dir, "gh", &["auth", "status"]) {
        Ok(_) => (true, true, None),
        Err(_) => (
            true,
            false,
            Some("CLI `gh` instalada, mas não autenticada (`gh auth login`).".to_string()),
        ),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhPrJson {
    number: u64,
    url: String,
    state: String,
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

pub(crate) fn parse_gh_pr_json(raw: &str) -> Result<PrStatusReport, String> {
    let parsed: GhPrJson =
        serde_json::from_str(raw).map_err(|e| format!("JSON inválido do gh pr view: {e}"))?;
    let pr_state = match parsed.state.to_uppercase().as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ => PrState::Open,
    };
    let has_conflicts = parsed
        .mergeable
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("CONFLICTING"));

    let mut failed_names = Vec::new();
    let mut running_count = 0usize;
    let mut passed_count = 0usize;
    for check in &parsed.status_check_rollup {
        let name = check
            .name
            .as_deref()
            .or(check.context.as_deref())
            .unwrap_or("check");
        let conclusion = check.conclusion.as_deref().unwrap_or("");
        let status = check.status.as_deref().or(check.state.as_deref()).unwrap_or("");
        if conclusion.eq_ignore_ascii_case("FAILURE")
            || conclusion.eq_ignore_ascii_case("ERROR")
            || conclusion.eq_ignore_ascii_case("TIMED_OUT")
            || status.eq_ignore_ascii_case("FAILURE")
            || status.eq_ignore_ascii_case("ERROR")
        {
            failed_names.push(name.to_string());
        } else if status.eq_ignore_ascii_case("IN_PROGRESS")
            || status.eq_ignore_ascii_case("QUEUED")
            || status.eq_ignore_ascii_case("PENDING")
        {
            running_count += 1;
        } else if !conclusion.is_empty() || status.eq_ignore_ascii_case("SUCCESS") {
            passed_count += 1;
        }
    }

    let (ci_status, ci_summary) = if !failed_names.is_empty() {
        (
            CiStatus::Failed,
            Some(format!("Falha em: {}", failed_names.join(", "))),
        )
    } else if running_count > 0 {
        (
            CiStatus::Running,
            Some(format!("{running_count} check(s) em execução")),
        )
    } else if passed_count > 0 {
        (
            CiStatus::Passed,
            Some(format!("{passed_count} check(s) aprovados")),
        )
    } else {
        (CiStatus::None, None)
    };

    let review_comments_count = parsed.comments.len()
        + parsed
            .reviews
            .iter()
            .filter(|r| {
                r.state.as_deref() == Some("CHANGES_REQUESTED")
                    || r.body.as_deref().is_some_and(|b| !b.trim().is_empty())
            })
            .count();

    Ok(PrStatusReport {
        gh_available: true,
        gh_authenticated: true,
        gh_reason: None,
        pr_number: Some(parsed.number),
        pr_url: Some(parsed.url),
        pr_state: Some(pr_state),
        ci_status,
        ci_summary,
        has_conflicts,
        review_comments_count,
    })
}

fn find_linked_pr_ref(links: &[crate::db::Link]) -> Option<(String, Option<String>)> {
    links
        .iter()
        .find(|l| l.kind.as_deref().is_some_and(|k| k.eq_ignore_ascii_case("pr")))
        .map(|l| (l.id.clone(), l.url.clone()))
}

pub fn open_card_pr(app: &AppHandle, project_id: i64, item_id: &str) -> Result<PrStatusReport, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let project = db.project(project_id).map_err(|e| e.to_string())?;
    let item = db.read_card(project_id, item_id).map_err(|e| e.to_string())?;
    let dir = item
        .worktree_path
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(&project.path));

    let (gh_ok, auth_ok, reason) = check_gh_ready(&dir);
    if !gh_ok || !auth_ok {
        return Err(reason.unwrap_or_else(|| "gh indisponível.".to_string()));
    }
    let branch = item
        .branch
        .clone()
        .filter(|b| !b.trim().is_empty())
        .ok_or_else(|| "O card não possui branch associada.".to_string())?;

    run_bin(&dir, "git", &["push", "-u", "origin", &branch])?;

    let mut body = String::new();
    if let Some(plan) = item.plan.as_deref().filter(|p| !p.trim().is_empty()) {
        body.push_str("## Plano\n");
        body.push_str(plan.trim());
        body.push_str("\n\n");
    }
    if let Some(desc) = item.description.as_deref().filter(|d| !d.trim().is_empty()) {
        body.push_str("## Contexto\n");
        body.push_str(desc.trim());
        body.push_str("\n\n");
    }
    body.push_str(&format!("Card: `{}`", item.id));

    let pr_url = run_bin(
        &dir,
        "gh",
        &["pr", "create", "--head", &branch, "--title", &item.title, "--body", &body],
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
            label: Some(format!("PR #{ref_id}")),
            url: Some(pr_url.clone()),
        },
    );
    let _ = db.add_card_activity(project_id, &item.id, &format!("PR aberto: {pr_url}"));
    let _ = emit_backlog_changed(app, project_id);

    let report = PrStatusReport {
        gh_available: true,
        gh_authenticated: true,
        gh_reason: None,
        pr_number,
        pr_url: Some(pr_url),
        pr_state: Some(PrState::Open),
        ci_status: CiStatus::Running,
        ci_summary: None,
        has_conflicts: false,
        review_comments_count: 0,
    };
    if let Ok(mut cache) = PR_STATUS_CACHE.lock() {
        cache.insert((project_id, item.id), report.clone());
    }
    Ok(report)
}

pub fn check_card_pr(app: &AppHandle, project_id: i64, item_id: &str) -> Result<PrStatusReport, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let project = db.project(project_id).map_err(|e| e.to_string())?;
    let item = db.read_card(project_id, item_id).map_err(|e| e.to_string())?;
    let dir = item
        .worktree_path
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(&project.path));

    let (gh_ok, auth_ok, reason) = check_gh_ready(&dir);
    if !gh_ok || !auth_ok {
        return Ok(PrStatusReport {
            gh_available: gh_ok,
            gh_authenticated: auth_ok,
            gh_reason: reason,
            pr_number: None,
            pr_url: None,
            pr_state: None,
            ci_status: CiStatus::None,
            ci_summary: None,
            has_conflicts: false,
            review_comments_count: 0,
        });
    }

    let linked = find_linked_pr_ref(&item.links);
    let target = linked
        .as_ref()
        .map(|(r, _)| r.clone())
        .or_else(|| item.branch.clone())
        .ok_or_else(|| "O card não possui PR nem branch vinculada.".to_string())?;

    let raw = run_bin(
        &dir,
        "gh",
        &[
            "pr",
            "view",
            &target,
            "--json",
            "number,url,state,mergeable,statusCheckRollup,comments,reviews",
        ],
    )?;
    let report = parse_gh_pr_json(&raw)?;
    if let Ok(mut cache) = PR_STATUS_CACHE.lock() {
        cache.insert((project_id, item.id.clone()), report.clone());
    }

    handle_pr_transitions(app, project_id, &item, &report);
    Ok(report)
}

fn handle_pr_transitions(
    app: &AppHandle,
    project_id: i64,
    item: &crate::db::BacklogItem,
    report: &PrStatusReport,
) {
    let db_state = app.state::<DbState>();
    let Ok(db) = db_state.require() else {
        return;
    };
    let state = app.state::<AppState>();
    let leader = Agent::from_stored(&item.who).unwrap_or_else(Agent::axiom);

    match report.pr_state {
        Some(PrState::Merged) => {
            if item.column.as_deref() != Some("Done") {
                let _ = db.close_card(project_id, &item.id, "automatico");
                let _ = db.add_card_activity(
                    project_id,
                    &item.id,
                    &format!("PR #{} mesclado; card concluído.", report.pr_number.unwrap_or(0)),
                );
                schedule_done_cleanup(app, project_id, &item.id);
                let _ = emit_backlog_changed(app, project_id);
            }
            return;
        }
        Some(PrState::Closed) => {
            let _ = open_decision(
                app,
                &state,
                &leader,
                project_id,
                Some(&item.id),
                &item.title,
                SlotDecision {
                    kind: DecisionKind::AcaoManual,
                    title: "PR fechado sem merge".to_string(),
                    detail: format!("O PR de {} foi fechado sem merge.", item.id),
                    options: vec!["Reabrir trabalho".to_string(), "Arquivar card".to_string()],
                    questions: Vec::new(),
                },
            );
            return;
        }
        _ => {}
    }

    if report.ci_status == CiStatus::Failed || report.has_conflicts {
        if db.is_agent_paused(project_id, &leader).unwrap_or(false) {
            return;
        }
        let max_attempts = db
            .project(project_id)
            .map(|p| p.verification_max_attempts)
            .unwrap_or(3)
            .max(1);
        if item.auto_attempts + 1 >= max_attempts {
            let _ = open_decision(
                app,
                &state,
                &leader,
                project_id,
                Some(&item.id),
                &item.title,
                SlotDecision {
                    kind: DecisionKind::AcaoManual,
                    title: "CI / Conflito no PR".to_string(),
                    detail: report
                        .ci_summary
                        .clone()
                        .unwrap_or_else(|| "Conflito com a branch base.".to_string()),
                    options: vec!["Corrigir manualmente".to_string()],
                    questions: Vec::new(),
                },
            );
            let _ = emit_state(app, project_id, leader, AgentState::Waiting, Some(&item.id));
            return;
        }

        let _ = db.bump_auto_attempts(project_id, &item.id);
        let detail = report
            .ci_summary
            .as_deref()
            .unwrap_or("Conflito de merge detectado no PR.");
        let snippet: String = detail.chars().take(LOG_TAIL_CHARS).collect();
        let prompt = format!(
            "O PR do card {} · {} precisa de ajuste: {snippet}. Corrija e faça push.",
            item.id, item.title
        );
        let app_clone = app.clone();
        let item_id = item.id.clone();
        tauri::async_runtime::spawn(async move {
            let state = app_clone.state::<AppState>();
            let ctx = RequestContext::new(None, Some(item_id), None);
            if let Err(err) = handle_request_from(
                &app_clone,
                &state,
                &prompt,
                Speaker::from(Agent::ember()),
                leader,
                project_id,
                ctx,
            )
            .await
            {
                let _ = report_failure(&app_clone, project_id, &err);
            }
        });
    }
}

pub fn card_git_status(app: &AppHandle, project_id: i64, item_id: &str) -> Result<CardGitStatus, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let item = db.read_card(project_id, item_id).map_err(|e| e.to_string())?;

    let has_worktree = item
        .worktree_path
        .as_deref()
        .is_some_and(|p| Path::new(p).is_dir());

    let (additions, deletions) = if let Some(wt) = item.worktree_path.as_deref().filter(|p| Path::new(p).is_dir()) {
        compute_card_diff(Path::new(wt), &item.id, DiffScope::Card)
            .map(|r| (r.total_additions, r.total_deletions))
            .unwrap_or((0, 0))
    } else {
        (0, 0)
    };

    let linked_pr = find_linked_pr_ref(&item.links);
    let cached = PR_STATUS_CACHE
        .lock()
        .ok()
        .and_then(|c| c.get(&(project_id, item.id.clone())).cloned());

    let pr_number = cached
        .as_ref()
        .and_then(|c| c.pr_number)
        .or_else(|| linked_pr.as_ref().and_then(|(id, _)| id.parse::<u64>().ok()));
    let pr_url = cached
        .as_ref()
        .and_then(|c| c.pr_url.clone())
        .or_else(|| linked_pr.and_then(|(_, url)| url));

    Ok(CardGitStatus {
        branch: item.branch,
        additions,
        deletions,
        has_worktree,
        pr_number,
        pr_url,
        pr_state: cached.as_ref().and_then(|c| c.pr_state),
        ci_status: cached.map(|c| c.ci_status).unwrap_or(CiStatus::None),
    })
}

pub fn spawn_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(PR_POLL_INTERVAL);
        loop {
            interval.tick().await;
            let app_clone = app.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let db_state = app_clone.state::<DbState>();
                let Ok(db) = db_state.require() else {
                    return;
                };
                let Ok(projects) = db.list_projects() else {
                    return;
                };
                for project in projects {
                    let Ok(snapshot) = db.list_backlog(project.id) else {
                        continue;
                    };
                    for item in snapshot.items {
                        if item.column.as_deref() == Some("Done") {
                            continue;
                        }
                        if find_linked_pr_ref(&item.links).is_some() {
                            let _ = check_card_pr(&app_clone, project.id, &item.id);
                        }
                    }
                }
            })
            .await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let report = parse_gh_pr_json(failed_json).unwrap();
        assert_eq!(report.pr_number, Some(42));
        assert_eq!(report.pr_state, Some(PrState::Open));
        assert_eq!(report.ci_status, CiStatus::Failed);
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
        let merged = parse_gh_pr_json(merged_json).unwrap();
        assert_eq!(merged.pr_state, Some(PrState::Merged));
        assert_eq!(merged.ci_status, CiStatus::Passed);
        assert!(!merged.has_conflicts);
    }
}
