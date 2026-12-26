use tauri::{AppHandle, Manager};

use crate::i18n::{format, text, Locale};
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::state::AppState;

use super::error::FlowError;
use super::prompts::ToolPromptMode;

// A interface envia estes textos exatos; a tradução fica só na exibição.
pub const PLAN_APPROVE: &str = "Aprovar plano";
pub const PLAN_ADJUST: &str = "Ajustar";
pub const PLAN_OPTIONS: [&str; 2] = [PLAN_APPROVE, PLAN_ADJUST];

const MODE_KEYS: [(ExecutionMode, &str); 4] = [
    (ExecutionMode::Manual, "planning.modeManual"),
    (ExecutionMode::Planning, "planning.modePlanning"),
    (ExecutionMode::Auto, "planning.modeAuto"),
    (ExecutionMode::Bypass, "planning.modeBypass"),
];

// Fail-closed: só o texto exato aprova; qualquer outra resposta vira pedido de ajuste e a tela segue planejando.
pub(super) fn apply_answer(app: &AppHandle, origin: &ExecutionOrigin, answer: &str) -> Result<String, FlowError> {
    let locale = crate::i18n::locale_from_app(app);
    if answer.trim() != PLAN_APPROVE {
        let motive = answer
            .trim()
            .strip_prefix(PLAN_ADJUST)
            .map(|rest| rest.trim_start_matches(':').trim())
            .unwrap_or(answer.trim());
        return Ok(format(locale, "planning.adjust", &[("motive", motive)]));
    }
    let restored = app
        .state::<AppState>()
        .permissions
        .leave_planning(app, origin)
        .map_err(|error| FlowError::PlanApproval(error.to_string()))?;
    Ok(match restored {
        Some(mode) => format(locale, "planning.approvedModeRestored", &[("mode", mode_label(locale, mode))]),
        None => text(locale, "planning.approved").to_string(),
    })
}

fn mode_label(locale: Locale, mode: ExecutionMode) -> &'static str {
    MODE_KEYS
        .iter()
        .find(|(candidate, _)| *candidate == mode)
        .map_or("", |(_, key)| text(locale, key))
}

// Sem ferramentas o agente não abre rodadas de perguntas: a nota só entra quando ele pode usá-la.
pub(super) fn mode_notes(
    app: &AppHandle,
    origin: &ExecutionOrigin,
    tool_mode: ToolPromptMode,
    locale: Locale,
) -> (Option<&'static str>, Option<&'static str>) {
    let planning = app.state::<AppState>().permissions.mode(app, origin) == ExecutionMode::Planning;
    if planning && tool_mode != ToolPromptMode::None {
        (
            Some(text(locale, "prompts.planningInterview")),
            Some(text(locale, "prompts.planningInterviewFollowUp")),
        )
    } else {
        (None, None)
    }
}
