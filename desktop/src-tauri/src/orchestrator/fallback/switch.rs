// Cadeia de substitutos esgotada: o app não escolhe outro provedor sozinho, pergunta ao usuário.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentProfile};
use crate::events::DecisionKind;
use crate::i18n::{self, locale_from_app};
use crate::mcp::SlotDecision;
use crate::permissions::ExecutionMode;
use crate::providers::{ModelTier, ProviderRegistry};
use crate::state::{AppState, PendingDecision};

use super::super::economy::ModelPolicy;
use super::super::emit::emit;
use super::super::ephemeral_decision::publish_ephemeral_decision;
use super::super::error::FlowError;
use super::candidates::resolve_candidates_with;
use super::cooldown::{install_override, now_millis_u64};
use super::model::{LlmTarget, OverrideReason, ResolvedCandidate, TemporaryOverride, DEFAULT_COOLDOWN_SECS};
use super::settings::{load_global_active_llm, load_global_fallback};

const SWITCH_PREFIX: &str = "provider-switch:";
const MAX_SWITCH_OPTIONS: usize = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SwitchChoice {
    label: String,
    pub cli: String,
    pub model: String,
    model_tier: Option<ModelTier>,
    pub reasoning_effort: Option<String>,
    command: String,
}

// Onde o agente parou: vira a origem do desvio temporário, para ele voltar quando o provedor liberar.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentStop {
    pub cli: String,
    pub model: String,
    pub tier: Option<ModelTier>,
    pub reasoning_effort: Option<String>,
    pub reason: OverrideReason,
    pub release_at_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SwitchPayload {
    choices: Vec<SwitchChoice>,
    // Vazio na thread aberta direto com o provedor: nela a escolha troca o modelo da própria thread.
    stop: Option<AgentStop>,
    // Pedido a reenviar quando o turno é da equipe; a thread relê a própria conversa.
    request: Option<String>,
    cwd_override: Option<String>,
}

pub(crate) struct AcceptedSwitch {
    pub choice: SwitchChoice,
    pub by_agent: bool,
    pub request: Option<String>,
    pub cwd_override: Option<String>,
}

pub(crate) struct SwitchPlace {
    pub project_id: i64,
    pub room_id: Option<String>,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
}

pub(crate) struct SwitchOffer<'a> {
    pub app: &'a AppHandle,
    pub state: &'a AppState,
    pub agent: &'a Agent,
    // Ausente na thread direta com o provedor, que não tem perfil de agente.
    pub profile: Option<&'a AgentProfile>,
    pub place: SwitchPlace,
    pub mode: ExecutionMode,
    pub failed: (String, String),
    pub stop: Option<AgentStop>,
    pub request: Option<String>,
    pub cwd_override: Option<String>,
    pub reason: String,
}

// Um modelo por provedor: o principal do usuário vem primeiro, depois os que não falharam.
fn alternatives(offer: &SwitchOffer<'_>) -> Result<Vec<ResolvedCandidate>, FlowError> {
    let SwitchOffer { app, state, agent, mode, failed, .. } = offer;
    let providers = app.state::<ProviderRegistry>();
    let own = offer.profile.cloned().unwrap_or_else(|| AgentProfile::for_thread(agent.as_str(), "", ""));
    let installed = providers.list().map_err(|error| FlowError::CliUnavailable(error.to_string()))?;
    let main = load_global_active_llm(app);
    let targets = own
        .fallback
        .iter()
        .cloned()
        .chain(main.clone())
        .chain(installed.into_iter().map(|provider| LlmTarget {
            cli: provider.id,
            model_tier: own.model_tier,
            model: None,
            reasoning_effort: None,
        }))
        .collect();
    let probe = AgentProfile {
        cli: String::new(),
        model: String::new(),
        follow_default_llm: false,
        fallback: targets,
        economy_model: None,
        ..own
    };
    let policy = ModelPolicy { agent: Some((*agent).clone()), route: None };
    let mut found = resolve_candidates_with(
        agent,
        &probe,
        &providers,
        state,
        None,
        &load_global_fallback(app),
        Some(*mode),
        &policy,
    );
    let locale = locale_from_app(app);
    found.retain(|candidate| {
        // Provedor sem modelo configurado nunca foi preparado pelo usuário.
        !candidate.model.is_empty()
            && (&candidate.cli, &candidate.model) != (&failed.0, &failed.1)
            && candidate.program(locale, agent).is_ok()
    });
    let mut seen = HashSet::new();
    found.retain(|candidate| seen.insert(candidate.cli.clone()));
    found.sort_by_key(|candidate| {
        (main.as_ref().is_none_or(|main| main.cli != candidate.cli), candidate.cli == failed.0)
    });
    found.truncate(MAX_SWITCH_OPTIONS);
    Ok(found)
}

fn already_asked(state: &AppState, agent: &Agent, place: &SwitchPlace) -> Result<bool, FlowError> {
    let decisions = state.decisions.lock().map_err(|_| FlowError::DecisionsPoisoned)?;
    Ok(decisions.values().any(|pending| {
        pending.request.starts_with(SWITCH_PREFIX)
            && pending.agent == *agent
            && pending.project_id == place.project_id
            && pending.room_id == place.room_id
            && pending.channel_id == place.channel_id
            && pending.item_id == place.item_id
    }))
}

// Devolve se há uma pergunta aberta; sem outro provedor disponível, a falha segue sozinha para a conversa.
pub(crate) fn offer_switch(offer: SwitchOffer<'_>) -> Result<bool, FlowError> {
    if already_asked(offer.state, offer.agent, &offer.place)? {
        return Ok(true);
    }
    let found = alternatives(&offer)?;
    if found.is_empty() {
        return Ok(false);
    }
    let locale = locale_from_app(offer.app);
    let providers = offer.app.state::<ProviderRegistry>();
    let failed_label = providers.get(&offer.failed.0).map_or_else(|_| offer.failed.0.clone(), |provider| provider.label);
    let choices: Vec<SwitchChoice> = found
        .into_iter()
        .map(|candidate| SwitchChoice {
            label: i18n::format(
                locale,
                "ephemeral.fallbackUseOption",
                &[("provider", &candidate.provider.label), ("model", &candidate.model)],
            ),
            cli: candidate.cli,
            model: candidate.model,
            model_tier: candidate.model_tier,
            reasoning_effort: candidate.reasoning_effort,
            command: candidate.command,
        })
        .collect();
    let mut options: Vec<String> = choices.iter().map(|choice| choice.label.clone()).collect();
    options.push(i18n::text(locale, "ephemeral.fallbackCancel").to_string());
    let detail_key = if offer.stop.is_some() { "ephemeral.fallbackAskAgentDetail" } else { "ephemeral.fallbackAskDetail" };
    let detail = i18n::format(
        locale,
        detail_key,
        &[
            ("agent", offer.profile.map_or(offer.agent.as_str(), |profile| &profile.name)),
            ("provider", &failed_label),
            ("model", &offer.failed.1),
            ("reason", &offer.reason),
        ],
    );
    let payload = SwitchPayload {
        choices,
        stop: offer.stop.clone(),
        request: offer.request.clone(),
        cwd_override: offer.cwd_override.clone(),
    };
    let request = format!(
        "{SWITCH_PREFIX}{}",
        serde_json::to_string(&payload).map_err(|error| FlowError::CliUnavailable(error.to_string()))?
    );
    let decision = SlotDecision {
        kind: DecisionKind::Escolha,
        title: i18n::text(locale, "ephemeral.fallbackAskTitle").to_string(),
        detail,
        options,
        questions: Vec::new(),
    };
    publish(&offer, &request, decision)?;
    Ok(true)
}

fn publish(offer: &SwitchOffer<'_>, request: &str, decision: SlotDecision) -> Result<(), FlowError> {
    let SwitchOffer { app, state, agent, place, .. } = offer;
    if let Some(room_id) = &place.room_id {
        publish_ephemeral_decision(app, state, agent, place.project_id, room_id, request, decision)?;
        return Ok(());
    }
    let pending = PendingDecision {
        agent: (*agent).clone(),
        project_id: place.project_id,
        kind: decision.kind,
        title: decision.title,
        detail: decision.detail,
        request: request.to_string(),
        item_id: place.item_id.clone(),
        options: decision.options,
        questions: decision.questions,
        channel_id: place.channel_id,
        room_id: None,
    };
    let id = super::super::decision_store::persist(app, &pending)?;
    let event = pending.event(id);
    state.decisions.lock().map_err(|_| FlowError::DecisionsPoisoned)?.insert(id, pending);
    emit(app, event)?;
    crate::shell::sync_user_attention(app, true);
    Ok(())
}

pub(crate) fn is_switch_decision(request: &str) -> bool {
    request.starts_with(SWITCH_PREFIX)
}

// `None` quando o usuário não escolheu um provedor: nada muda e nada é reenviado.
pub(crate) fn accept_switch(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    request: &str,
    answer: &str,
) -> Option<AcceptedSwitch> {
    let payload: SwitchPayload = serde_json::from_str(request.strip_prefix(SWITCH_PREFIX)?).ok()?;
    let choice = payload
        .choices
        .into_iter()
        .find(|choice| choice.label.eq_ignore_ascii_case(answer.trim()))?;
    let by_agent = payload.stop.is_some();
    if let Some(stop) = payload.stop {
        let now_ms = now_millis_u64();
        let temporary = TemporaryOverride {
            agent: agent.clone(),
            cli: choice.cli.clone(),
            model: choice.model.clone(),
            model_tier: choice.model_tier,
            reasoning_effort: choice.reasoning_effort.clone(),
            command: choice.command.clone(),
            original_cli: stop.cli,
            original_model: stop.model,
            original_tier: stop.tier,
            original_reasoning_effort: stop.reasoning_effort,
            reason: stop.reason,
            applied_at: now_ms,
            expires_at: stop.release_at_ms.or_else(|| Some(now_ms.saturating_add(DEFAULT_COOLDOWN_SECS * 1000))),
        };
        install_override(app, state, temporary, stop.release_at_ms);
    }
    Some(AcceptedSwitch {
        choice,
        by_agent,
        request: payload.request,
        cwd_override: payload.cwd_override,
    })
}
