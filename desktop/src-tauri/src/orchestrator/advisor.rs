use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{artifact_id, DbState};
use crate::events::{DecisionKind, Speaker};
use crate::i18n::{locale_from_app, tr, Locale};
use crate::mcp::SlotDecision;
use crate::plan_proposal::{parse_proposal, PlanLot};
use crate::providers::ModelTier;
use crate::state::AppState;

use super::advisor_config::{AdvisorConfig, AdvisorMode};
use super::economy_config::is_effort;
use super::emit::{emit_feed_note, now_millis};
use super::error::FlowError;
use super::fallback::ask_with_fallback;
use super::routing::{set_advisor_override, OverrideSource, StepOverride};
use super::turns::open_decision;

const DECISION_PREFIX: &str = "advisor-plan:";
const TURN_TIMEOUT: Duration = Duration::from_secs(120);
const UNCHANGED: &str = "-";
const MARKER_VERDICT: &str = "#veredito";
const MARKER_STAGE: &str = "#etapa";
const STAGE_FIELDS: usize = 4;

const ANSWER_APPLY: [&str; 2] = ["Aplicar", "Apply"];
const ANSWER_ALWAYS: [&str; 2] = ["Aplicar e sempre automático", "Apply and always automatic"];
const ANSWER_IGNORE: [&str; 2] = ["Ignorar", "Ignore"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Follow,
    Adjust,
    Escalate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StageAdvice {
    pub n: u32,
    pub tier: Option<ModelTier>,
    pub effort: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Advice {
    pub verdict: Verdict,
    pub summary: String,
    pub stages: Vec<StageAdvice>,
}

// Etapa já ligada ao agente que a executa: é o que viaja na decisão de "perguntar" até a resposta.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct StagePick {
    n: u32,
    agent: String,
    tier: Option<ModelTier>,
    effort: Option<String>,
    reason: String,
}

#[derive(Serialize, Deserialize)]
struct PendingAdvice {
    item_id: String,
    picks: Vec<StagePick>,
}

fn parse_tier(raw: &str) -> Option<ModelTier> {
    serde_json::from_value(serde_json::Value::String(raw.trim().to_ascii_lowercase())).ok()
}

fn parse_verdict(raw: &str) -> Option<Verdict> {
    match raw.trim().to_lowercase().as_str() {
        "seguir" => Some(Verdict::Follow),
        "ajustar" => Some(Verdict::Adjust),
        "escalar" => Some(Verdict::Escalate),
        _ => None,
    }
}

// `#veredito seguir|ajustar|escalar <resumo>` e uma `#etapa <n>|<nível>|<esforço>|<motivo>` por etapa; "-" deixa o campo como está.
// Linha ilegível, etapa que não existe no plano ou sem nada a mudar é descartada; sem veredito válido, não há conselho.
pub(crate) fn parse_advice(text: &str, valid_stages: &[u32]) -> Option<Advice> {
    let mut verdict = None;
    let mut summary = String::new();
    let mut stages: Vec<StageAdvice> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix(MARKER_VERDICT) {
            let (word, tail) = rest.trim().split_once(char::is_whitespace).unwrap_or((rest.trim(), ""));
            if let Some(parsed) = parse_verdict(word) {
                verdict = Some(parsed);
                summary = tail.trim().to_string();
            }
        } else if let Some(rest) = line.strip_prefix(MARKER_STAGE) {
            let fields: Vec<&str> = rest.trim().splitn(STAGE_FIELDS, '|').map(str::trim).collect();
            let [n, tier, effort, reason] = fields[..] else { continue };
            let Ok(n) = n.parse::<u32>() else { continue };
            if !valid_stages.contains(&n) || stages.iter().any(|stage| stage.n == n) {
                continue;
            }
            let tier = (tier != UNCHANGED).then(|| parse_tier(tier)).flatten();
            let effort = (effort != UNCHANGED && is_effort(&effort.to_lowercase())).then(|| effort.to_lowercase());
            if tier.is_some() || effort.is_some() {
                stages.push(StageAdvice { n, tier, effort, reason: reason.to_string() });
            }
        }
    }
    let verdict = verdict?;
    if verdict == Verdict::Follow {
        stages.clear();
    }
    Some(Advice { verdict, summary, stages })
}

fn picks_for(advice: &Advice, lots: &[PlanLot]) -> Vec<StagePick> {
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

fn plan_prompt(title: &str, description: &str, effort: Option<i64>, lots: &[PlanLot]) -> String {
    let mut text = format!(
        "Card: {title}\n{description}\nEsforço estimado (Fibonacci): {}\n\nEtapas do plano:\n",
        effort.map_or("não estimado".to_string(), |value| value.to_string())
    );
    for lot in lots {
        text.push_str(&format!(
            "- etapa {} ({}): {} | meta: {} | tarefas: {}\n",
            lot.n,
            lot.who.as_deref().unwrap_or("sem agente"),
            lot.title,
            lot.meta,
            lot.tasks.join("; ")
        ));
    }
    text.push_str(
        "\nDecida, para cada etapa que precise de mais ou menos modelo, o nível (basic, intermediate ou advanced) e o esforço \
         (low, medium, high, xhigh ou max). Comece barato: só eleve o que for realmente complexo ou arriscado.\n\
         Responda só com marcadores, sem texto fora deles:\n\
         #veredito seguir|ajustar|escalar <resumo em uma frase>\n\
         #etapa <n>|<nível ou ->|<esforço ou ->|<motivo curto>\n\
         Use seguir quando nada precisa mudar (sem linhas #etapa).",
    );
    text
}

// Chamado quando o plano é aprovado. Roda solto: falha ou demora do Advisor nunca atrapalha a gravação do plano.
pub(crate) fn on_plan_approved(app: &AppHandle, project_id: i64, item_id: &str) {
    let app = app.clone();
    let item_id = item_id.to_string();
    tauri::async_runtime::spawn(async move {
        let outcome = tokio::time::timeout(TURN_TIMEOUT, advise_plan(&app, project_id, &item_id)).await;
        let failure = match outcome {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error,
            Err(_) => "o Advisor demorou demais para responder".to_string(),
        };
        let locale = locale_from_app(&app);
        let text = format!(
            "{} {failure}",
            tr(locale, "O Advisor não conseguiu avaliar o plano:", "The Advisor could not assess the plan:")
        );
        let _ = emit_feed_note(&app, project_id, Speaker::Agent(Agent::advisor()), &text, now_millis().unwrap_or(0));
    });
}

async fn advise_plan(app: &AppHandle, project_id: i64, item_id: &str) -> Result<(), String> {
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
        .ok_or_else(|| "o plano não tem proposta gravada".to_string())?;
    let lots = parse_proposal(&proposal).lots;
    if lots.is_empty() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let team = app.state::<crate::agents::AgentRegistry>().team().map_err(|error| error.to_string())?;
    let mut profile = team
        .profile(&Agent::advisor())
        .cloned()
        .ok_or_else(|| "o agente Advisor não existe".to_string())?;
    profile.model_tier = Some(settings.light_tier);
    let role = profile.extra_instructions.clone();
    let cli = state.cli().unwrap_or_else(|_| PathBuf::from("claude"));
    let prompt = plan_prompt(&card.title, card.description.as_deref().unwrap_or_default(), card.effort, &lots);
    let reply = ask_with_fallback(app, &state, &cli, &Agent::advisor(), &profile, &prompt, &role)
        .await
        .map_err(|error| error.to_string())?;
    let valid: Vec<u32> = lots.iter().map(|lot| lot.n).collect();
    let advice = parse_advice(&reply.text, &valid).ok_or_else(|| "a resposta não veio no formato esperado".to_string())?;
    let picks = picks_for(&advice, &lots);
    if picks.is_empty() {
        return Ok(());
    }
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

fn describe(picks: &[StagePick]) -> String {
    picks
        .iter()
        .map(|pick| {
            let tier = pick.tier.map_or(UNCHANGED.to_string(), |tier| format!("{tier:?}").to_lowercase());
            format!("etapa {} ({}): {tier}/{}", pick.n, pick.agent, pick.effort.as_deref().unwrap_or(UNCHANGED))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn notify_applied(app: &AppHandle, project_id: i64, advice: &Advice, applied: Vec<StagePick>) {
    if applied.is_empty() {
        return;
    }
    let locale = locale_from_app(app);
    let text = format!(
        "{} {} — {}",
        tr(locale, "O Advisor ajustou o modelo das etapas:", "The Advisor adjusted the model for the steps:"),
        describe(&applied),
        advice.summary
    );
    let _ = emit_feed_note(app, project_id, Speaker::Agent(Agent::advisor()), &text, now_millis().unwrap_or(0));
}

fn answer_options(locale: Locale) -> Vec<String> {
    let index = usize::from(matches!(locale, Locale::EnUs));
    vec![ANSWER_APPLY[index].to_string(), ANSWER_ALWAYS[index].to_string(), ANSWER_IGNORE[index].to_string()]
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
            title: tr(locale, "Ajustar o modelo das etapas?", "Adjust the model for the steps?").to_string(),
            detail: format!("{}\n\n{}", advice.summary, describe(picks)),
            options: answer_options(locale),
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
    let is = |options: [&str; 2]| options.contains(&answer);
    if is(ANSWER_ALWAYS) {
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
    if is(ANSWER_APPLY) || is(ANSWER_ALWAYS) {
        apply_picks(app, project_id, &pending.item_id, &pending.picks, OverrideSource::AdvisorAccepted)
            .map_err(FlowError::DatabaseUnavailable)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/advisor_tests.rs"]
mod tests;
