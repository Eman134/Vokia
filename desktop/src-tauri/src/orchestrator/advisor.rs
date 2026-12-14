use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::TurnUsage;
use crate::db::{artifact_id, DbState, NewUsageRecord};
use crate::events::{DecisionKind, Speaker};
use crate::i18n::{locale_from_app, tr, Locale};
use crate::mcp::SlotDecision;
use crate::plan_proposal::{parse_proposal, PlanLot};
use crate::providers::ModelTier;
use crate::state::AppState;

use super::advisor_config::{AdvisorConfig, AdvisorMode, AdvisorSettings};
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
const CONTEXT_ACTIVITY_LINES: usize = 12;
const QA_MIN_EFFORT: i64 = 5;
const CONSULT_ACTIVITY_PREFIX: &str = "Advisor consultado por";
const CONSULT_INSTRUCTIONS: &str = "\nDê um parecer curto (até 8 linhas): comece com `seguir`, `ajustar` ou `escalar`, depois os passos objetivos e, se couber, o nível e o esforço recomendados para a etapa.";
const CONSULT_REMINDER: &str = "O parecer é uma recomendação: pese com seriedade, mas adapte se a evidência do código disser outra coisa. Se discordar por um dado que o Advisor não viu, consulte de novo com esse dado em vez de mudar de rumo em silêncio.";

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
        let failure = match advise_plan(&app, project_id, &item_id).await {
            Ok(()) => return,
            Err(error) => error,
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
    let prompt = plan_prompt(&card.title, card.description.as_deref().unwrap_or_default(), card.effort, &lots);
    let reply = consult(app, project_id, Some(item_id), "triage", settings.light_tier, &prompt).await?;
    let valid: Vec<u32> = lots.iter().map(|lot| lot.n).collect();
    let advice = parse_advice(&reply, &valid).ok_or_else(|| "a resposta não veio no formato esperado".to_string())?;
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

// Um turno do Advisor no nível pedido, pela mesma cadeia de fallback dos demais agentes.
async fn consult(
    app: &AppHandle,
    project_id: i64,
    item_id: Option<&str>,
    origin: &str,
    tier: ModelTier,
    prompt: &str,
) -> Result<String, String> {
    let state = app.state::<AppState>();
    let team = app.state::<crate::agents::AgentRegistry>().team().map_err(|error| error.to_string())?;
    let mut profile = team
        .profile(&Agent::advisor())
        .cloned()
        .ok_or_else(|| "o agente Advisor não existe".to_string())?;
    profile.model_tier = Some(tier);
    let role = profile.extra_instructions.clone();
    let cli = state.cli().unwrap_or_else(|_| PathBuf::from("claude"));
    let advisor = Agent::advisor();
    let started_at = Instant::now();
    let turn = ask_with_fallback(app, &state, &cli, &advisor, &profile, prompt, &role);
    match tokio::time::timeout(TURN_TIMEOUT, turn).await {
        Ok(Ok(reply)) => {
            let duration_ms = started_at.elapsed().as_millis() as u64;
            record_advisor_usage(app, project_id, item_id, origin, &profile, reply.usage.as_ref(), duration_ms);
            Ok(reply.text)
        }
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err("o Advisor demorou demais para responder".to_string()),
    }
}

fn record_advisor_usage(
    app: &AppHandle,
    project_id: i64,
    item_id: Option<&str>,
    origin: &str,
    profile: &crate::agents::AgentProfile,
    reply_usage: Option<&TurnUsage>,
    duration_ms: u64,
) {
    let occurred_at = match now_millis() {
        Ok(ms) => ms as i64,
        Err(_) => return,
    };
    let fallback_usage;
    let usage = match reply_usage {
        Some(u) => u,
        None => {
            fallback_usage = TurnUsage {
                provider: (!profile.cli.trim().is_empty()).then(|| profile.cli.clone()),
                model: (!profile.model.trim().is_empty()).then(|| profile.model.clone()),
                ..TurnUsage::default()
            };
            &fallback_usage
        }
    };
    let record = NewUsageRecord::from_turn_usage(
        occurred_at,
        Some(project_id),
        item_id.map(str::to_string),
        Agent::advisor().as_str(),
        origin,
        usage,
        duration_ms,
    );
    if let Some(db) = app.state::<DbState>().db() {
        let _ = db.record_usage(&record);
    }
}

fn settings_of(app: &AppHandle, project_id: i64) -> Result<AdvisorSettings, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    Ok(AdvisorConfig::load(db).settings_for(project_id).clone())
}

fn card_context(app: &AppHandle, project_id: i64, item_id: &str) -> Result<String, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let card = db.read_card(project_id, item_id).map_err(|error| error.to_string())?;
    let mut text = format!("Card {} · {}\n{}\n", card.id, card.title, card.description.as_deref().unwrap_or_default());
    if let Some(plan) = db.plan_proposal_text(project_id, item_id).map_err(|error| error.to_string())? {
        text.push_str(&format!("\nPlano:\n{plan}\n"));
    }
    text.push_str("\nCritérios de aceite:\n");
    for criterion in &card.criteria {
        text.push_str(&format!("- [{}] {}\n", if criterion.done { "x" } else { " " }, criterion.text));
    }
    text.push_str("\nAtividade recente:\n");
    let skip = card.activity.len().saturating_sub(CONTEXT_ACTIVITY_LINES);
    for entry in card.activity.iter().skip(skip) {
        text.push_str(&format!("- {}\n", entry.text));
    }
    Ok(text)
}

fn note(app: &AppHandle, project_id: i64, text: &str) {
    let _ = emit_feed_note(app, project_id, Speaker::Agent(Agent::advisor()), text, now_millis().unwrap_or(0));
}

// Consulta de um agente (ou da pessoa) sem descrever nada: o contexto do card vai por conta do backend.
pub(crate) async fn consult_for_agent(
    app: &AppHandle,
    project_id: i64,
    caller: Option<&Agent>,
    item_id: Option<&str>,
    question: Option<&str>,
) -> Result<String, String> {
    let settings = settings_of(app, project_id)?;
    if settings.mode == AdvisorMode::Off {
        return Err("O Advisor está desligado neste projeto.".to_string());
    }
    let who = caller.map_or("usuário".to_string(), ToString::to_string);
    let mut prompt = String::new();
    if let Some(item_id) = item_id {
        let db_state = app.state::<DbState>();
        let db = db_state.require().map_err(|error| error.to_string())?;
        let marker = format!("{CONSULT_ACTIVITY_PREFIX} {who}");
        let used = db
            .read_card(project_id, item_id)
            .map_err(|error| error.to_string())?
            .activity
            .iter()
            .filter(|entry| entry.text.starts_with(&marker))
            .count();
        if used >= usize::try_from(settings.max_consults_per_step).unwrap_or(usize::MAX) {
            return Err(format!(
                "Limite de {} consultas ao Advisor neste card atingido; siga com o que já foi orientado.",
                settings.max_consults_per_step
            ));
        }
        prompt.push_str(&card_context(app, project_id, item_id)?);
    }
    prompt.push_str(&format!("\nQuem consulta: {who}.\n"));
    if let Some(question) = question.map(str::trim).filter(|question| !question.is_empty()) {
        prompt.push_str(&format!("Foco da consulta: {question}\n"));
    }
    prompt.push_str(CONSULT_INSTRUCTIONS);
    let origin = if item_id.is_some() { "card" } else { "quick" };
    let reply = consult(app, project_id, item_id, origin, settings.consult_tier, &prompt).await?;
    if let Some(item_id) = item_id {
        let db_state = app.state::<DbState>();
        if let Ok(db) = db_state.require() {
            let _ = db.add_card_activity(project_id, item_id, &format!("{CONSULT_ACTIVITY_PREFIX} {who}."));
        }
    }
    note(app, project_id, &format!("{who} consultou o Advisor: {}", reply.trim()));
    Ok(format!("{reply}\n\n{CONSULT_REMINDER}"))
}

// Revisão antes de fechar o card: Some(motivo) quando o Advisor pede ajuste. Falha do Advisor nunca barra a entrega.
pub(crate) async fn review_delivery(app: &AppHandle, project_id: i64, item_id: &str) -> Option<String> {
    let settings = settings_of(app, project_id).ok()?;
    if settings.mode == AdvisorMode::Off || !settings.review {
        return None;
    }
    let prompt = format!(
        "{}\nRevise se a entrega cumpre os critérios e o plano. Responda só com `#veredito seguir|ajustar|escalar <motivo em uma frase>`; use seguir quando estiver pronto.",
        card_context(app, project_id, item_id).ok()?
    );
    let outcome = consult(app, project_id, Some(item_id), "review", settings.consult_tier, &prompt).await;
    let advice = match outcome.map(|text| parse_advice(&text, &[])) {
        Ok(Some(advice)) => advice,
        Ok(None) => return None,
        Err(error) => {
            note(app, project_id, &format!("O Advisor não conseguiu revisar {item_id}: {error}"));
            return None;
        }
    };
    note(app, project_id, &format!("Revisão do Advisor em {item_id}: {}", advice.summary));
    (advice.verdict != Verdict::Follow).then_some(advice.summary)
}

// QA na passagem de etapa: resumo e verificação, só em card de esforço médio ou maior, solto para não prender a passagem.
pub(crate) fn qa_on_passage(app: &AppHandle, project_id: i64, item_id: &str, from: &Agent, to: &Agent) {
    let (app, item_id) = (app.clone(), item_id.to_string());
    let (from, to) = (from.to_string(), to.to_string());
    tauri::async_runtime::spawn(async move {
        let Ok(settings) = settings_of(&app, project_id) else { return };
        if settings.mode == AdvisorMode::Off || !settings.handoff_qa {
            return;
        }
        let db_state = app.state::<DbState>();
        let Ok(db) = db_state.require() else { return };
        let Ok(card) = db.read_card(project_id, &item_id) else { return };
        if card.effort.unwrap_or(0) < QA_MIN_EFFORT {
            return;
        }
        let Ok(context) = card_context(&app, project_id, &item_id) else { return };
        let prompt = format!(
            "{context}\nPassagem de {from} para {to}. Resuma em até 4 linhas o que foi feito e aponte o que {to} deve conferir antes de seguir. Sem marcadores."
        );
        match consult(&app, project_id, Some(&item_id), "review", settings.consult_tier, &prompt).await {
            Ok(text) => note(&app, project_id, &format!("QA da passagem {from} → {to} em {item_id}: {}", text.trim())),
            Err(error) => note(&app, project_id, &format!("O Advisor não conseguiu fazer o QA de {item_id}: {error}")),
        }
    });
}

// Devolução: o Advisor decide se o agente precisa de mais modelo. Automático aplica; perguntar só recomenda no feed.
pub(crate) fn reevaluate_after_return(app: &AppHandle, project_id: i64, item_id: &str, agent: &Agent, motive: &str) {
    let (app, item_id, agent, motive) = (app.clone(), item_id.to_string(), agent.clone(), motive.to_string());
    tauri::async_runtime::spawn(async move {
        let Ok(settings) = settings_of(&app, project_id) else { return };
        if settings.mode == AdvisorMode::Off || !settings.reevaluate || agent.is_outside_map() {
            return;
        }
        let Ok(context) = card_context(&app, project_id, &item_id) else { return };
        let prompt = format!(
            "{context}\nO card voltou a {agent} pelo motivo: {motive}.\nDecida se {agent} precisa de mais modelo para refazer. Responda só com marcadores:\n\
             #veredito seguir|ajustar|escalar <resumo>\n#etapa 1|<nível ou ->|<esforço ou ->|<motivo curto>\n(nível: basic, intermediate ou advanced; esforço: low, medium, high, xhigh ou max; sem mudança, use seguir.)"
        );
        let advice = match consult(&app, project_id, Some(&item_id), "review", settings.consult_tier, &prompt).await {
            Ok(text) => parse_advice(&text, &[1]),
            Err(error) => {
                note(&app, project_id, &format!("O Advisor não conseguiu reavaliar {item_id}: {error}"));
                return;
            }
        };
        let Some(stage) = advice.as_ref().and_then(|advice| advice.stages.first()) else { return };
        let summary = advice.as_ref().map_or("", |advice| advice.summary.as_str());
        if settings.mode == AdvisorMode::Auto {
            let db_state = app.state::<DbState>();
            let Ok(db) = db_state.require() else { return };
            let step = StepOverride { tier: stage.tier, effort: stage.effort.clone(), source: OverrideSource::Advisor };
            if set_advisor_override(db, project_id, &item_id, &agent, step).unwrap_or(false) {
                note(&app, project_id, &format!("O Advisor reforçou o modelo de {agent} em {item_id}: {summary}"));
            }
        } else {
            let wanted = describe(&[StagePick { n: stage.n, agent: agent.to_string(), tier: stage.tier, effort: stage.effort.clone(), reason: stage.reason.clone() }]);
            note(&app, project_id, &format!("O Advisor recomenda reforçar {agent} em {item_id} ({wanted}): {summary}"));
        }
    });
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
