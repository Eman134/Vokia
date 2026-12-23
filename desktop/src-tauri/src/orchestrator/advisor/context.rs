use std::path::Path;
use std::process::Command;

use tauri::{AppHandle, Manager};

use crate::claude::{ToolCategory, ToolStatus, TurnActivity};
use crate::db::DbState;
use crate::i18n::{self, locale_from_app, Locale};

const CONTEXT_ACTIVITY_LINES: usize = 12;
const MAX_REQUEST_CHARS: usize = 2400;
const MAX_DELIVERY_CHARS: usize = 3200;
const MAX_DIFF_CHARS: usize = 1400;
const MAX_TOOL_LINES: usize = 20;
const MAX_TOOL_RESULT_CHARS: usize = 160;

fn clip_text(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let count = trimmed.chars().count();
    if count <= max_chars {
        return trimmed.to_string();
    }
    let head: String = trimmed.chars().take(max_chars).collect();
    format!("{head}…")
}

pub(super) fn card_context(app: &AppHandle, project_id: i64, item_id: &str) -> Result<String, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let card = db.read_card(project_id, item_id).map_err(|error| error.to_string())?;
    let locale = locale_from_app(app);
    let mut text = format!(
        "Card {} · {}\n{}\n",
        card.id,
        card.title,
        card.description.as_deref().unwrap_or_default()
    );
    if let Some(plan) = db.plan_proposal_text(project_id, item_id).map_err(|error| error.to_string())? {
        let heading = i18n::text(locale, "orchestrator.advisor.context.plan");
        text.push_str(&format!("\n{heading}:\n{plan}\n"));
    }
    let criteria_heading = i18n::text(locale, "orchestrator.advisor.context.criteria");
    text.push_str(&format!("\n{criteria_heading}:\n"));
    for criterion in &card.criteria {
        text.push_str(&format!("- [{}] {}\n", if criterion.done { "x" } else { " " }, criterion.text));
    }
    let activity_heading = i18n::text(locale, "orchestrator.advisor.context.recentActivity");
    text.push_str(&format!("\n{activity_heading}:\n"));
    let skip = card.activity.len().saturating_sub(CONTEXT_ACTIVITY_LINES);
    for entry in card.activity.iter().skip(skip) {
        text.push_str(&format!("- {}\n", entry.text));
    }
    Ok(text)
}

pub(crate) fn summarize_activity(activity: Option<&TurnActivity>) -> Option<String> {
    let tools = &activity?.tools;
    if tools.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    let skip = tools.len().saturating_sub(MAX_TOOL_LINES);
    for tool in tools.iter().skip(skip) {
        let status = match tool.status {
            ToolStatus::Ok => "ok",
            ToolStatus::Failed => "FAILED",
            ToolStatus::Running => "running",
        };
        let cat = match tool.category {
            ToolCategory::Edit => "edit",
            ToolCategory::Command => "cmd",
            ToolCategory::Read => "read",
            ToolCategory::Search => "search",
            ToolCategory::List => "list",
            ToolCategory::Web => "web",
            ToolCategory::Mcp => "mcp",
            ToolCategory::App => "app",
            ToolCategory::Agent => "agent",
            ToolCategory::Plan => "plan",
            ToolCategory::Other => "tool",
        };
        let mut line = format!("- [{cat}:{status}] {}", tool.name);
        if !tool.target.trim().is_empty() {
            line.push_str(&format!(" ({})", clip_text(&tool.target, 100)));
        }
        if let (Some(a), Some(r)) = (tool.added, tool.removed) {
            line.push_str(&format!(" +{a}/-{r}"));
        }
        if let Some(code) = tool.exit_code.filter(|&c| c != 0) {
            line.push_str(&format!(" exit={code}"));
        }
        if tool.status == ToolStatus::Failed {
            if let Some(res) = tool.result.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                line.push_str(&format!(" => {}", clip_text(res, MAX_TOOL_RESULT_CHARS)));
            }
        }
        lines.push(line);
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

pub(super) fn git_diff_summary(working_dir: &Path) -> Option<String> {
    if !working_dir.exists() {
        return None;
    }
    let status = Command::new("git")
        .args(["status", "--short"])
        .current_dir(working_dir)
        .output()
        .ok()?;
    if !status.status.success() {
        return None;
    }
    let status_text = String::from_utf8_lossy(&status.stdout).trim().to_string();
    let stat = Command::new("git")
        .args(["diff", "--stat"])
        .current_dir(working_dir)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();
    if status_text.is_empty() && stat.is_empty() {
        return None;
    }
    let combined = match (status_text.is_empty(), stat.is_empty()) {
        (false, false) => format!("{status_text}\n\n{stat}"),
        (false, true) => status_text,
        (true, false) => stat,
        (true, true) => return None,
    };
    Some(clip_text(&combined, MAX_DIFF_CHARS))
}

pub(super) fn delegation_review_prompt(
    locale: Locale,
    requester: &str,
    agent_name: &str,
    request: &str,
    delivery: &str,
    card_ctx: Option<&str>,
    activity: Option<&str>,
    git_summary: Option<&str>,
    round: u32,
    max_rounds: u32,
    previous_feedback: Option<&str>,
) -> String {
    let mut parts = Vec::new();
    parts.push(i18n::format(
        locale,
        "orchestrator.advisor.prompts.delegationHeader",
        &[
            ("requester", requester),
            ("agent", agent_name),
            ("round", &round.to_string()),
            ("maxRounds", &max_rounds.to_string()),
        ],
    ));
    if let Some(ctx) = card_ctx {
        parts.push(ctx.trim().to_string());
    }
    let req_label = i18n::text(locale, "orchestrator.advisor.context.delegationRequest");
    parts.push(format!("{req_label}:\n{}", clip_text(request, MAX_REQUEST_CHARS)));
    let del_label = i18n::text(locale, "orchestrator.advisor.context.delivery");
    parts.push(format!("{del_label}:\n{}", clip_text(delivery, MAX_DELIVERY_CHARS)));
    if let Some(act) = activity {
        let act_label = i18n::text(locale, "orchestrator.advisor.context.toolsUsed");
        parts.push(format!("{act_label}:\n{act}"));
    }
    if let Some(diff) = git_summary {
        let diff_label = i18n::text(locale, "orchestrator.advisor.context.gitChanges");
        parts.push(format!("{diff_label}:\n{diff}"));
    }
    if let Some(prev) = previous_feedback {
        let prev_label = i18n::text(locale, "orchestrator.advisor.context.previousFeedback");
        parts.push(format!("{prev_label}:\n{prev}"));
    }
    parts.push(i18n::text(locale, "orchestrator.advisor.prompts.delegationInstructions").to_string());
    parts.join("\n\n")
}
