use crate::claude::{ClaudeError, ToolCategory, ToolStatus, TurnActivity};

use super::super::error::FlowError;
use super::detection::normalize_for_match;
use super::model::TurnFailureKind;

// Só falha de compactação ou queda abrupta da CLI dão direito à retomada única, seja qual for o provedor.
pub fn classify_turn_failure(error: &FlowError) -> TurnFailureKind {
    if error.is_limit() || error.is_model_unavailable() || error.is_provider_disabled() {
        return TurnFailureKind::Other;
    }
    match error {
        FlowError::Claude(claude_err) => classify_claude_error(claude_err),
        _ => TurnFailureKind::Other,
    }
}

fn classify_claude_error(error: &ClaudeError) -> TurnFailureKind {
    match error {
        ClaudeError::ForCli { inner, .. } => classify_claude_error(inner),
        ClaudeError::UsageLimit(_)
        | ClaudeError::LimitExhausted
        | ClaudeError::ModelUnavailable { .. }
        | ClaudeError::ProviderAuthOrBilling { .. }
        | ClaudeError::BypassUnsupported { .. } => TurnFailureKind::Other,
        ClaudeError::Reported(msg) => {
            if is_compaction_error_text(msg) {
                TurnFailureKind::Compaction
            } else {
                TurnFailureKind::Other
            }
        }
        ClaudeError::Exit { message, .. } | ClaudeError::SessionClosed(message) => {
            if is_compaction_error_text(message) {
                TurnFailureKind::Compaction
            } else {
                TurnFailureKind::ProviderExit
            }
        }
        ClaudeError::MissingResult => TurnFailureKind::ProviderExit,
        ClaudeError::Spawn(_)
        | ClaudeError::InvalidJson(_)
        | ClaudeError::Timeout(_)
        | ClaudeError::UnexpectedTool(_)
        | ClaudeError::Mcp(_) => TurnFailureKind::Other,
    }
}

fn is_compaction_error_text(text: &str) -> bool {
    let lower = normalize_for_match(text);
    lower.contains("compaction")
        || lower.contains("compact_context")
        || lower.contains("context_compaction")
        || lower.contains("failed to compact")
        || lower.contains("auto-compact")
        || lower.contains("compactacao")
}

pub fn executed_action_tool(activity: Option<&TurnActivity>) -> bool {
    activity.is_some_and(|act| {
        act.tools.iter().any(|tool| {
            matches!(
                tool.category,
                ToolCategory::Edit
                    | ToolCategory::Command
                    | ToolCategory::Mcp
                    | ToolCategory::App
                    | ToolCategory::Web
            )
        })
    })
}

// Gravar plano, card ou artefato pelo Vokia já devolve a confirmação da ferramenta: só mexer no projeto pede teste.
pub fn changed_project(activity: Option<&TurnActivity>) -> bool {
    activity.is_some_and(|act| {
        act.tools.iter().any(|tool| match tool.category {
            ToolCategory::Edit => true,
            ToolCategory::Command => !tool.target.trim_start().starts_with(VOKIA_CLI),
            _ => false,
        })
    })
}

// Evidência é um comando de teste, build, lint ou typecheck que terminou com sucesso.
pub fn has_verification_evidence(activity: Option<&TurnActivity>) -> bool {
    let Some(activity) = activity else {
        return false;
    };
    activity.tools.iter().any(|tool| {
        if tool.category != ToolCategory::Command || tool.status != ToolStatus::Ok {
            return false;
        }
        let target = tool.target.to_ascii_lowercase();
        let exit_ok = tool.exit_code.is_none_or(|code| code == 0);
        if !exit_ok {
            return false;
        }
        VERIFICATION_CMD_HINTS
            .iter()
            .any(|hint| target.contains(hint))
    })
}

const VOKIA_CLI: &str = "vokia-cli";

const VERIFICATION_CMD_HINTS: &[&str] = &[
    "test",
    "check",
    "typecheck",
    "lint",
    "build",
    "clippy",
    "pytest",
    "vitest",
    "jest",
    "playwright",
    "tsc",
    "verify",
];
