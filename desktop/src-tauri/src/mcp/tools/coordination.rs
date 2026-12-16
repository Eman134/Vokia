use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry, Team};
use crate::commands::channels::post_agent_message;
use crate::commands::dispatcher::list_commands_for_locale;
use crate::commands::orchestration::{read_movements, read_orchestration};
use crate::db::{DbState, OrchestrationSnapshot, REQUEST_KIND_VALUES, WHEN_EVENT_VALUES};
use crate::events::{RequestProposal, VokiaEvent};
use crate::i18n::{format, locale_from_app, text, Locale};
use crate::orchestration::policy::check_intent;
use crate::orchestrator::delegation_brief::{role_summary, BriefFields};
use crate::orchestrator::{variables_listing, with_cache};
use crate::state::AppState;
use crate::task::{Change, VarValue};

use super::super::registry::Binding;
use super::super::slot::{Delegation, DelegationIntent, SlotDecision};
use super::backlog::{ember_delegation_to_leader, ensure_title_length};
use super::{
    refusal_or_system, to_json, ToolText, DECISION_ALREADY_REGISTERED, DECISION_REGISTERED,
    DELEGATIONS_HEADER, DELEGATION_CONTINUE, DELEGATION_GENERAL_KIND, DELEGATION_LIMIT,
    DELEGATION_NOTICE_STATUS, DELEGATION_NO_ITEM, DELEGATION_NO_PROVIDER, DELEGATION_NO_TOOLS,
    DELEGATION_PENDING_STATUS, DELEGATION_REGISTERED, DELEGATION_REPLACED, DELEGATION_TO_SELF,
    EMPTY_VALUE, INVALID_OP, MAX_DELEGATIONS_PER_REPLY, NON_INTEGER_VALUE,
    NO_VARIABLES_IN_EXCHANGE, OP_APPEND, OP_SET, PROBLEM_ACTIVITY, PROBLEM_EMPTY, PROBLEM_EVENT,
    PROBLEM_NOTICE, PROBLEM_RECORDED, PROPOSAL_ALREADY_REGISTERED, PROPOSAL_EMPTY_TITLE,
    PROPOSAL_REGISTERED, SYSTEM_FAILURE, UNSUPPORTED_VALUE, VARIABLES_FAILURE,
};
#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct SetVariableArgs {
    name: String,
    op: String,
    value: Value,
    share: Option<bool>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct DelegateArgs {
    agent: String,
    // Sessões anteriores à v0.28 ainda chamam com `request` no histórico; o brief continua validado.
    #[serde(alias = "request")]
    task: String,
    what: Option<String>,
    why: Option<String>,
    #[serde(rename = "where")]
    where_: Option<String>,
    when: Option<String>,
    done: Option<String>,
    limits: Option<String>,
    returns: Option<String>,
    kind: Option<String>,
    event: Option<String>,
    item_id: Option<String>,
    ping_seconds: Option<u64>,
    notify: Option<bool>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct DecisionArgs {
    kind: String,
    title: String,
    detail: Option<String>,
    options: Option<Vec<String>>,
    #[serde(default)]
    questions: Vec<crate::events::DecisionQuestion>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct ProposalArgs {
    title: String,
    detail: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct CommandsListArgs {
    domain: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct ReportProblemArgs {
    problem: String,
    item_id: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct PostChannelArgs {
    channel: String,
    text: String,
}

pub(super) fn get_variables(app: &AppHandle, binding: &Binding) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<AppState>();
    with_cache(&state, binding.project_id, |cache| {
        Ok(variables_listing(cache, &binding.agent))
    })
    .map_err(|_| VARIABLES_FAILURE.get(locale).to_string())
}

pub(super) fn set_variable(app: &AppHandle, binding: &Binding, args: SetVariableArgs) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    if !binding.slot.lock().variables_enabled {
        return Err(NO_VARIABLES_IN_EXCHANGE.get(locale).to_string());
    }
    let name = args.name.trim().to_string();
    let changes = variable_changes(locale, &name, &args)?;
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|_| VARIABLES_FAILURE.get(locale).to_string())?;
    let state = app.state::<AppState>();
    let applied = with_cache(&state, binding.project_id, |cache| {
        Ok(cache.apply_changes(&binding.agent, changes, &team))
    })
    .map_err(|_| VARIABLES_FAILURE.get(locale).to_string())?;
    if !applied.rejected.is_empty() {
        return Err(format!(
            "Variável recusada: {}.",
            applied.rejected.join("; ")
        ));
    }
    let mut slot = binding.slot.lock();
    slot.variables.created_variable |= applied.created_variable;
    slot.variables.changed_value |= applied.changed_value;
    slot.variables.accepted.extend(applied.accepted);
    Ok(format!("Variável {name} registrada."))
}

fn variable_changes(
    locale: Locale,
    name: &str,
    args: &SetVariableArgs,
) -> Result<Vec<Change>, String> {
    let share = args.share.unwrap_or(true);
    match args.op.as_str() {
        OP_SET => Ok(vec![Change::Set {
            name: name.to_string(),
            value: variable_value(locale, &args.value)?,
            share,
        }]),
        OP_APPEND => Ok(vec![Change::Append {
            name: name.to_string(),
            item: item_text(locale, &args.value)?,
            share,
        }]),
        _ => Err(INVALID_OP.get(locale).to_string()),
    }
}

// Texto numérico vira número, como na linha `$nome = valor`.
fn variable_value(locale: Locale, value: &Value) -> Result<VarValue, String> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .map(VarValue::Number)
            .ok_or_else(|| NON_INTEGER_VALUE.get(locale).to_string()),
        Value::String(text) if !text.trim().is_empty() => Ok(VarValue::from_text(text.trim())),
        Value::String(_) => Err(EMPTY_VALUE.get(locale).to_string()),
        _ => Err(UNSUPPORTED_VALUE.get(locale).to_string()),
    }
}

fn item_text(locale: Locale, value: &Value) -> Result<String, String> {
    match value {
        Value::Number(number) => Ok(number.to_string()),
        Value::String(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        Value::String(_) => Err(EMPTY_VALUE.get(locale).to_string()),
        _ => Err(UNSUPPORTED_VALUE.get(locale).to_string()),
    }
}

pub(super) fn delegate(app: &AppHandle, binding: &Binding, args: DelegateArgs) -> ToolText {
    let notify = args.notify.unwrap_or(false);
    let brief = BriefFields {
        what: args.what,
        why: args.why,
        where_: args.where_,
        when: args.when,
        task: args.task.trim().to_string(),
        done: args.done,
        limits: args.limits,
        returns: args.returns,
    };
    brief.validate(notify)?;
    let locale = locale_from_app(app);
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    let name = args.agent.trim();
    let Some(helper) = team.named(name) else {
        let colleagues: Vec<&str> = team
            .profiles()
            .iter()
            .filter(|profile| profile.id != binding.agent)
            .map(|profile| profile.name.as_str())
            .collect();
        return Err(format(
            locale,
            DELEGATION_UNKNOWN_AGENT,
            &[("name", name), ("colleagues", &colleagues.join(", "))],
        ));
    };
    if helper == binding.agent {
        return Err(text(locale, DELEGATION_TO_SELF).to_string());
    }
    let kind = optional_choice(
        args.kind.as_deref(),
        REQUEST_KIND_VALUES,
        KIND_INVALID,
        locale,
    )?;
    let event = optional_choice(
        args.event.as_deref(),
        WHEN_EVENT_VALUES,
        EVENT_INVALID,
        locale,
    )?;
    let item_id = args
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .or_else(|| binding.slot.lock().item_id.clone());
    if item_id.is_some() && !notify {
        // O provedor efetivo pode vir do LLM padrão escolhido pelo usuário, não só do perfil do agente.
        let provider = crate::orchestrator::fallback::effective_provider_for(
            app,
            &app.state::<crate::state::AppState>(),
            &team,
            &helper,
            None,
        );
        let missing = match provider {
            None => Some(DELEGATION_NO_PROVIDER),
            Some(provider) if !provider.has_tools() => Some(DELEGATION_NO_TOOLS),
            Some(_) => None,
        };
        if let Some(key) = missing {
            return Err(format(locale, key, &[("agent", team.name_of(&helper))]));
        }
    }
    check_item(app, binding.project_id, item_id.as_deref())?;
    let solo_mode = is_solo_card(app, binding.project_id, item_id.as_deref());
    let is_observer_consult = matches!(kind, Some("revisar") | Some("pesquisar"));
    if solo_mode && !notify && binding.agent != Agent::ember() && !is_observer_consult {
        return Err(text(locale, DELEGATION_SOLO_CARD).to_string());
    }
    let intent = DelegationIntent {
        kind: kind.map(str::to_string),
        event: event.map(str::to_string),
        item_id,
        ping_seconds: args.ping_seconds,
        notify,
    };
    check_delegation_room(&binding.slot.lock().delegations, &helper, &intent, locale)?;
    let snapshot = orchestration_snapshot(app)?;
    if !notify {
        // O Ember fica fora do mapa: a regra dele é só a de delegar a líderes, não as setas entre camadas.
        if binding.agent == Agent::ember() {
            if !solo_mode {
                ember_delegation_to_leader(app, binding, &helper, intent.item_id.as_deref())?;
            }
        } else if !(solo_mode && is_observer_consult) {
            check_intent(
                snapshot.as_ref(),
                &team,
                &binding.agent,
                &helper,
                kind,
                event,
            )?;
        }
    }
    // Aviso não é trabalho: vai como texto simples, sem as seções do pedido.
    let request = if notify {
        brief.task
    } else {
        let role = role_summary(app, &team, snapshot.as_ref(), &helper);
        let rendered = brief.render(&role, intent.kind.as_deref(), intent.item_id.as_deref());
        if solo_mode && is_observer_consult && binding.agent != Agent::ember() {
            format!("{}\n\n{rendered}", text(locale, SOLO_OBSERVER_BANNER))
        } else {
            rendered
        }
    };
    let delegation = Delegation {
        agent: helper,
        request,
        intent,
    };
    let mut slot = binding.slot.lock();
    // Reenviar ao mesmo agente, tipo e item costuma ser correção do pedido: vale o último.
    let headline = match slot
        .delegations
        .iter()
        .position(|registered| registered.same_slot(&delegation.agent, &delegation.intent))
    {
        Some(index) => {
            let headline = format(
                locale,
                DELEGATION_REPLACED,
                &[("agent", team.name_of(&delegation.agent))],
            );
            slot.delegations[index] = delegation;
            headline
        }
        None => {
            slot.delegations.push(delegation);
            DELEGATION_REGISTERED.get(locale).to_string()
        }
    };
    Ok(delegation_registered(
        &headline,
        &slot.delegations,
        &team,
        locale,
    ))
}

const SOLO_OBSERVER_BANNER: &str = "mcpResults.soloObserverBanner";

fn is_solo_card(app: &AppHandle, project_id: i64, item_id: Option<&str>) -> bool {
    let Some(id) = item_id else {
        return false;
    };
    let state = app.state::<DbState>();
    let Ok(db) = state.require() else {
        return false;
    };
    db.execution_style_of(project_id, id)
        .ok()
        .flatten()
        .as_deref()
        == Some("solo")
}

// Substituir não ocupa vaga nova; o teto é só de pedidos de trabalho, para um aviso não tomar a vaga de uma delegação.
fn check_delegation_room(
    registered: &[Delegation],
    helper: &Agent,
    intent: &DelegationIntent,
    locale: Locale,
) -> Result<(), String> {
    let work = registered
        .iter()
        .filter(|delegation| !delegation.intent.notify && !delegation.same_slot(helper, intent))
        .count();
    if !intent.notify && work >= MAX_DELEGATIONS_PER_REPLY {
        return Err(format(
            locale,
            DELEGATION_LIMIT,
            &[("max", &MAX_DELEGATIONS_PER_REPLY.to_string())],
        ));
    }
    Ok(())
}

fn delegation_registered(
    headline: &str,
    delegations: &[Delegation],
    team: &Team,
    locale: Locale,
) -> String {
    let lines: Vec<String> = delegations
        .iter()
        .map(|delegation| {
            let status = if delegation.intent.notify {
                DELEGATION_NOTICE_STATUS
            } else {
                DELEGATION_PENDING_STATUS
            };
            format!(
                "- {} · {} · {} · {}",
                team.name_of(&delegation.agent),
                delegation
                    .intent
                    .kind
                    .as_deref()
                    .unwrap_or(DELEGATION_GENERAL_KIND.get(locale)),
                delegation
                    .intent
                    .item_id
                    .as_deref()
                    .unwrap_or(DELEGATION_NO_ITEM.get(locale)),
                status.get(locale),
            )
        })
        .collect();
    let used = delegations
        .iter()
        .filter(|delegation| !delegation.intent.notify)
        .count();
    let header = format(
        locale,
        DELEGATIONS_HEADER,
        &[
            ("used", &used.to_string()),
            ("max", &MAX_DELEGATIONS_PER_REPLY.to_string()),
        ],
    );
    format!(
        "{headline}\n{header}\n{}\n{}",
        lines.join("\n"),
        DELEGATION_CONTINUE.get(locale)
    )
}

const KIND_INVALID: &str = "mcpResults.delegationKindInvalid";
const EVENT_INVALID: &str = "mcpResults.delegationEventInvalid";
const CHOICE_ALLOWED: &str = "mcpResults.choiceAllowed";
const ITEM_NOT_IN_BACKLOG: &str = "mcpResults.itemNotInBacklog";
const DELEGATION_UNKNOWN_AGENT: &str = "mcpResults.delegationUnknownAgent";
const DELEGATION_SOLO_CARD: &str = "mcpResults.delegationSoloCard";

fn optional_choice<'a>(
    value: Option<&'a str>,
    allowed: &[&str],
    invalid: &str,
    locale: Locale,
) -> Result<Option<&'a str>, String> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if allowed.contains(&value) {
        Ok(Some(value))
    } else {
        Err(format(
            locale,
            CHOICE_ALLOWED,
            &[
                ("invalid", text(locale, invalid)),
                ("allowed", &allowed.join(", ")),
            ],
        ))
    }
}

// Item de outro projeto não existe aqui: a conferência é sempre no backlog do projeto da troca.
fn check_item(app: &AppHandle, project_id: i64, item: Option<&str>) -> Result<(), String> {
    let locale = crate::i18n::locale_from_app(app);
    let Some(item) = item.map(str::trim).filter(|item| !item.is_empty()) else {
        return Ok(());
    };
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    let backlog = db
        .list_backlog(project_id)
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    if backlog.items.iter().any(|candidate| candidate.id == item) {
        Ok(())
    } else {
        Err(format(
            locale_from_app(app),
            ITEM_NOT_IN_BACKLOG,
            &[("item", item)],
        ))
    }
}

pub(super) fn orchestration_snapshot(
    app: &AppHandle,
) -> Result<Option<OrchestrationSnapshot>, String> {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return Ok(None);
    };
    db.orchestration()
        .map(Some)
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())
}

pub(super) fn request_decision(app: &AppHandle, binding: &Binding, args: DecisionArgs) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let decision = SlotDecision::validated(
        &args.kind,
        &args.title,
        args.detail.as_deref().unwrap_or_default(),
        args.options.iter().flatten().map(String::as_str),
    )?
    .with_questions(args.questions, locale_from_app(app))?;
    let mut slot = binding.slot.lock();
    if slot.decision.is_some() {
        return Err(DECISION_ALREADY_REGISTERED.get(locale).to_string());
    }
    slot.decision = Some(decision);
    Ok(DECISION_REGISTERED.get(locale).to_string())
}

pub(super) fn propose_request(locale: Locale, binding: &Binding, args: ProposalArgs) -> ToolText {
    let title = args.title.trim();
    if title.is_empty() {
        return Err(PROPOSAL_EMPTY_TITLE.get(locale).to_string());
    }
    ensure_title_length(locale, title)?;
    let mut slot = binding.slot.lock();
    if slot.proposal.is_some() {
        return Err(PROPOSAL_ALREADY_REGISTERED.get(locale).to_string());
    }
    slot.proposal = Some(RequestProposal {
        title: title.to_string(),
        detail: args.detail.unwrap_or_default().trim().to_string(),
    });
    Ok(PROPOSAL_REGISTERED.get(locale).to_string())
}

pub(super) fn get_orchestration(app: &AppHandle) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let registry = app.state::<AgentRegistry>();
    let snapshot =
        read_orchestration(db, &registry).map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    to_json(locale, &snapshot)
}

pub(super) fn list_agents(app: &AppHandle) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let listing = app
        .state::<AgentRegistry>()
        .listing_for(
            &app.state::<crate::providers::ProviderRegistry>(),
            crate::i18n::locale_from_app(app),
        )
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    to_json(locale, &listing)
}

pub(super) fn list_movements(app: &AppHandle, binding: &Binding) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let movements = read_movements(db, binding.project_id)
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    to_json(locale, &movements)
}

pub(super) fn app_commands_list(app: &AppHandle, args: CommandsListArgs) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    to_json(
        locale,
        &list_commands_for_locale(args.domain.as_deref(), crate::i18n::locale_from_app(app)),
    )
}

// Fica no histórico do projeto e no card para que falhas do ambiente apareçam fora da conversa do agente.
pub(super) fn report_problem(
    app: &AppHandle,
    binding: &Binding,
    args: ReportProblemArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    let problem = args.problem.trim();
    if problem.is_empty() {
        return Err(PROBLEM_EMPTY.get(locale).to_string());
    }
    let item_id = args
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .or_else(|| binding.slot.lock().item_id.clone());
    check_item(app, binding.project_id, item_id.as_deref())?;
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    let agent = team.name_of(&binding.agent);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let payload = serde_json::json!({ "problem": problem }).to_string();
    let now_ms =
        crate::orchestrator::now_millis().map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    db.record_orchestration_event(
        binding.project_id,
        PROBLEM_EVENT,
        Some(binding.agent.as_str()),
        item_id.as_deref(),
        &payload,
        now_ms as i64,
    )
    .map_err(|error| refusal_or_system(locale, &error))?;
    if let Some(item) = item_id.as_deref() {
        let activity = format(
            locale,
            PROBLEM_ACTIVITY,
            &[("agent", agent), ("problem", problem)],
        );
        db.add_card_activity(binding.project_id, item, &activity)
            .map_err(|error| refusal_or_system(locale, &error))?;
        crate::orchestrator::emit_backlog_changed(app, binding.project_id)
            .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    }
    let message = format(
        locale,
        PROBLEM_NOTICE,
        &[("agent", agent), ("problem", problem)],
    );
    crate::orchestrator::emit(app, VokiaEvent::Error { message })
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    Ok(PROBLEM_RECORDED.get(locale).to_string())
}

pub(super) fn post_channel_message(
    app: &AppHandle,
    binding: &Binding,
    args: PostChannelArgs,
) -> ToolText {
    post_agent_message(
        app,
        binding.project_id,
        &binding.agent,
        &args.channel,
        &args.text,
    )?;
    Ok(format!(
        "Mensagem gravada no canal {}.",
        args.channel.trim()
    ))
}
