use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{artifact_id, DbState};
use crate::events::{DecisionKind, Speaker};
use crate::i18n::{self, locale_from_app, Locale};
use crate::mcp::SlotDecision;
use crate::plan_proposal::{parse_proposal, PlanLot};
use crate::providers::ModelTier;
use crate::state::AppState;

use super::super::advisor_config::{AdvisorConfig, AdvisorMode};
use super::super::emit::{emit_feed_note, now_millis};
use super::super::error::FlowError;
use super::super::routing::{set_advisor_override, OverrideSource, StepOverride};
use super::super::turns::open_decision;
use super::consult::consult;
use super::parse::{parse_advice, Advice, UNCHANGED};

const DECISION_PREFIX: &str = "advisor-plan:";
const KEY_ANSWER_APPLY: &str = "orchestrator.advisor.answers.apply";
const KEY_ANSWER_ALWAYS: &str = "orchestrator.advisor.answers.always";
const KEY_ANSWER_IGNORE: &str = "orchestrator.advisor.answers.ignore";

// Etapa já ligada ao agente que a executa: é o que viaja na decisão de "perguntar" até a resposta.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StagePick {
    pub n: u32,
    pub agent: String,
    pub tier: Option<ModelTier>,
    pub effort: Option<String>,
    pub reason: String,
}

#[derive(Serialize, Deserialize)]
struct PendingAdvice {
    item_id: String,
    picks: Vec<StagePick>,
}

pub(crate) fn picks_for(advice: &Advice, lots: &[PlanLot]) -> Vec<StagePick> {
    advice
        .stages
        .iter()
        .filter_map(|stage| {
            let lot = lots.iter().find(|lot| lot.n == stage.n)?;
            let agent = Agent::from_stored(lot.who.as_deref()?).filter(|agent| !agent.is_outside_map())?;
            Some(StagePick {
                n: stage.n,
                agent: agent.to_string(),
                tier: stage.tier,
                effort: stage.effort.clone(),
                reason: stage.reason.clone(),
            })
        })
        .collect()
}

pub(super) fn describe_picks(picks: &[StagePick]) -> String {
    picks
        .iter()
        .map(|pick| {
            let tier = pick.tier.map_or(UNCHANGED.to_string(), |tier| format!("{tier:?}").to_lowercase());
            format!("etapa {} ({}): {tier}/{}", pick.n, pick.agent, pick.effort.as_deref().unwrap_or(UNCHANGED))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn plan_prompt(locale: Locale, title: &str, description: &str, effort: Option<i64>, lots: &[PlanLot]) -> String {
    let effort_str = effort.map_or_else(
        || i18n::text(locale, "orchestrator.advisor.context.unestimated").to_string(),
        |value| value.to_string(),
    );
    let mut text = format!("Card: {title}\n{description}\nFibonacci: {effort_str}\n\n");
    for lot in lots {
        text.push_str(&format!(
            "- {} {} ({}): {} | {} | {}\n",
            i18n::text(locale, "orchestrator.advisor.context.stageLabel"),
            lot.n,
            lot.who.as_deref().unwrap_or("-"),
            lot.title,
            lot.meta,
            lot.tasks.join("; ")
        ));
    }
    text.push_str(i18n::text(locale, "orchestrator.advisor.prompts.planTriage"));
    text
}

// Chamado quando o plano é aprovado. Roda solto: falha ou demora do Advisor nunca atrapalha a gravação do plano.
pub(crate) fn on_plan_approved(app: &AppHandle, project_id: i64, item_id: &str) {
    let app = app.clone();
    let item_id = item_id.to_string();
    tauri::async_runtime::spawn(async move {
        let failure = match advise_plan(&app, project_id, &item_id).await {
            Ok(()) => return,
            Err(error) => error,
        };
        let locale = locale_from_app(&app);
        let err = failure.to_string();
        let text = i18n::format(locale, "orchestrator.advisor.assessFailed", &[("error", &err)]);
        let _ = emit_feed_note(&app, project_id, Speaker::Agent(Agent::advisor()), &text, now_millis().unwrap_or(0));
    });
}

async fn advise_plan(app: &AppHandle, project_id: i64, item_id: &str) -> Result<(), String> {
    let locale = locale_from_app(app);
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let config = AdvisorConfig::load(db);
    let settings = config.settings_for(project_id).clone();
    if settings.mode == AdvisorMode::Off || !settings.triage {
        return Ok(());
    }
    let card = db.read_card(project_id, item_id).map_err(|error| error.to_string())?;
    let proposal = db
        .plan_proposal_text(project_id, item_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| i18n::text(locale, "orchestrator.advisor.errors.noProposal").to_string())?;
    let lots = parse_proposal(&proposal).lots;
    if lots.is_empty() {
        return Ok(());
    }
    let prompt = plan_prompt(locale, &card.title, card.description.as_deref().unwrap_or_default(), card.effort, &lots);
    let reply = consult(app, project_id, Some(item_id), "triage", settings.light_tier, &prompt).await?;
    let valid: Vec<u32> = lots.iter().map(|lot| lot.n).collect();
    let advice = parse_advice(&reply, &valid)
        .ok_or_else(|| i18n::text(locale, "orchestrator.advisor.errors.unexpectedFormat").to_string())?;
    let picks = picks_for(&advice, &lots);
    if picks.is_empty() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    match settings.mode {
        AdvisorMode::Auto => {
            let applied = apply_picks(app, project_id, item_id, &picks, OverrideSource::Advisor)?;
            notify_applied(app, project_id, &advice, applied);
            Ok(())
        }
        AdvisorMode::Ask => ask_to_apply(app, &state, project_id, item_id, &advice, &picks).map_err(|error| error.to_string()),
        AdvisorMode::Off => Ok(()),
    }
}

fn apply_picks(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    picks: &[StagePick],
    source: OverrideSource,
) -> Result<Vec<StagePick>, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let mut applied = Vec::new();
    for pick in picks {
        let Some(agent) = Agent::from_stored(&pick.agent) else { continue };
        let stage_id = format!("{}.{}", artifact_id(item_id), pick.n);
        let step_override = StepOverride { tier: pick.tier, effort: pick.effort.clone(), source };
        if set_advisor_override(db, project_id, &stage_id, &agent, step_override)? {
            applied.push(pick.clone());
        }
    }
    Ok(applied)
}

fn notify_applied(app: &AppHandle, project_id: i64, advice: &Advice, applied: Vec<StagePick>) {
    if applied.is_empty() {
        return;
    }
    let locale = locale_from_app(app);
    let steps = describe_picks(&applied);
    let text = i18n::format(
        locale,
        "orchestrator.advisor.adjusted",
        &[("steps", &steps), ("summary", &advice.summary)],
    );
    let _ = emit_feed_note(app, project_id, Speaker::Agent(Agent::advisor()), &text, now_millis().unwrap_or(0));
}

fn answer_options(locale: Locale) -> Vec<String> {
    vec![
        i18n::text(locale, KEY_ANSWER_APPLY).to_string(),
        i18n::text(locale, KEY_ANSWER_ALWAYS).to_string(),
        i18n::text(locale, KEY_ANSWER_IGNORE).to_string(),
    ]
}

fn ask_to_apply(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
    advice: &Advice,
    picks: &[StagePick],
) -> Result<(), FlowError> {
    let locale = locale_from_app(app);
    let request = format!(
        "{DECISION_PREFIX}{}",
        serde_json::to_string(&PendingAdvice { item_id: item_id.to_string(), picks: picks.to_vec() })
            .map_err(|error| FlowError::DatabaseUnavailable(error.to_string()))?
    );
    open_decision(
        app,
        state,
        &Agent::advisor(),
        project_id,
        Some(item_id),
        &request,
        SlotDecision {
            kind: DecisionKind::Escolha,
            title: i18n::text(locale, "orchestrator.advisor.askTitle").to_string(),
            detail: format!("{}\n\n{}", advice.summary, describe_picks(picks)),
            options: answer_options(locale),
            questions: Vec::new(),
        },
    )
}

pub(crate) fn is_advisor_decision(request: &str) -> bool {
    request.starts_with(DECISION_PREFIX)
}

// Resposta desconhecida conta como "ignorar": na dúvida, nada muda.
pub(crate) fn apply_answer(app: &AppHandle, project_id: i64, request: &str, answer: &str) -> Result<(), FlowError> {
    let Some(pending) = request
        .strip_prefix(DECISION_PREFIX)
        .and_then(|json| serde_json::from_str::<PendingAdvice>(json).ok())
    else {
        return Ok(());
    };
    let answer = answer.trim();
    if i18n::matches_any_locale(KEY_ANSWER_ALWAYS, answer) {
        let db_state = app.state::<DbState>();
        let db = db_state.require()?;
        let config = AdvisorConfig::load(db);
        let mut settings = config.settings_for(project_id).clone();
        settings.mode = AdvisorMode::Auto;
        config
            .with_settings(Some(project_id), Some(settings))
            .and_then(|updated| updated.save(db))
            .map_err(FlowError::DatabaseUnavailable)?;
    }
    if i18n::matches_any_locale(KEY_ANSWER_APPLY, answer) || i18n::matches_any_locale(KEY_ANSWER_ALWAYS, answer) {
        apply_picks(app, project_id, &pending.item_id, &pending.picks, OverrideSource::AdvisorAccepted)
            .map_err(FlowError::DatabaseUnavailable)?;
    }
    Ok(())
}
