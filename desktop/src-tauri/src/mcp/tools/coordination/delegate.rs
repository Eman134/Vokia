use super::super::super::registry::Binding;
use super::super::super::slot::is_consult_kind;
use super::super::super::slot::Delegation;
use super::super::super::slot::DelegationIntent;
use super::super::backlog::ember_delegation_to_leader;
use super::super::ToolText;
use super::super::DELEGATIONS_HEADER;
use super::super::DELEGATION_CONTINUE;
use super::super::DELEGATION_GENERAL_KIND;
use super::super::DELEGATION_LIMIT;
use super::super::DELEGATION_NOTICE_STATUS;
use super::super::DELEGATION_NO_ITEM;
use super::super::DELEGATION_NO_PROVIDER;
use super::super::DELEGATION_NO_TOOLS;
use super::super::DELEGATION_PENDING_STATUS;
use super::super::DELEGATION_REGISTERED;
use super::super::DELEGATION_REPLACED;
use super::super::DELEGATION_TO_SELF;
use super::super::MAX_DELEGATIONS_PER_REPLY;
use super::super::SYSTEM_FAILURE;
use super::args::DelegateArgs;
use super::broadcast::delegate_to_everyone;
use super::snapshot::orchestration_snapshot;
use crate::agents::Agent;
use crate::agents::AgentRegistry;
use crate::agents::Team;
use crate::db::DbState;
use crate::db::REQUEST_KIND_VALUES;
use crate::db::WHEN_EVENT_VALUES;
use crate::i18n::format;
use crate::i18n::locale_from_app;
use crate::i18n::text;
use crate::i18n::Locale;
use crate::orchestration::policy::check_intent;
use crate::orchestrator::delegation_brief::role_summary;
use crate::orchestrator::delegation_brief::BriefFields;
use tauri::AppHandle;
use tauri::Manager;

pub(in crate::mcp::tools) fn delegate(
    app: &AppHandle,
    binding: &Binding,
    args: DelegateArgs,
) -> ToolText {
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
    if team.addresses_everyone(name) {
        let intent = DelegationIntent {
            kind: optional_choice(
                args.kind.as_deref(),
                REQUEST_KIND_VALUES,
                KIND_INVALID,
                locale,
            )?
            .map(str::to_string),
            event: None,
            item_id: informed_or_current_item(args.item_id.as_deref(), binding),
            ping_seconds: args.ping_seconds,
            notify,
        };
        check_item(app, binding.project_id, intent.item_id.as_deref())?;
        return delegate_to_everyone(app, binding, &team, brief, intent);
    }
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
    let item_id = informed_or_current_item(args.item_id.as_deref(), binding)
        .or_else(|| infer_unique_card_id(app, binding.project_id, &brief));
    if item_id.is_some() && !notify {
        if let Some(key) = missing_card_provider(app, &team, &helper) {
            return Err(format(locale, key, &[("agent", team.name_of(&helper))]));
        }
    }
    check_item(app, binding.project_id, item_id.as_deref())?;
    let solo_mode = is_solo_card(app, binding.project_id, item_id.as_deref());
    let is_observer_consult = is_consult_kind(kind);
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
    // Em thread avulsa sem card, o agente escolhe diretamente qualquer especialista disponível no elenco.
    let in_ephemeral_room = binding.room_id.is_some() && intent.item_id.is_none();
    if !notify && !in_ephemeral_room {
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
    // Revalida sob o mesmo lock para fechar corrida TOCTOU em chamadas paralelas de `delegate`.
    check_delegation_room(&slot.delegations, &delegation.agent, &delegation.intent, locale)?;
    // Reenviar ao mesmo agente, tipo e item costuma ser correção do pedido: vale o último.
    let target = delegation.agent.clone();
    let headline = if register_delegation(&mut slot.delegations, delegation) {
        format(
            locale,
            DELEGATION_REPLACED,
            &[("agent", team.name_of(&target))],
        )
    } else {
        DELEGATION_REGISTERED.get(locale).to_string()
    };
    Ok(delegation_registered(
        &headline,
        &slot.delegations,
        &team,
        locale,
    ))
}

fn informed_or_current_item(informed: Option<&str>, binding: &Binding) -> Option<String> {
    informed
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .or_else(|| binding.slot.lock().item_id.clone())
}

// Motivo pelo qual o agente não pode receber trabalho de card. O provedor efetivo pode vir do LLM padrão
// escolhido pelo usuário, não só do perfil do agente.
pub(super) fn missing_card_provider(
    app: &AppHandle,
    team: &Team,
    agent: &Agent,
) -> Option<&'static str> {
    let provider = crate::orchestrator::fallback::effective_provider_for(
        app,
        &app.state::<crate::state::AppState>(),
        team,
        agent,
        None,
    );
    match provider {
        None => Some(DELEGATION_NO_PROVIDER),
        Some(provider) if !provider.has_tools() => Some(DELEGATION_NO_TOOLS),
        Some(_) => None,
    }
}

// Devolve true quando a delegação substituiu outra da mesma vaga.
pub(super) fn register_delegation(registered: &mut Vec<Delegation>, delegation: Delegation) -> bool {
    match registered
        .iter()
        .position(|current| current.same_slot(&delegation.agent, &delegation.intent))
    {
        Some(index) => {
            registered[index] = delegation;
            true
        }
        None => {
            registered.push(delegation);
            false
        }
    }
}

pub(super) const SOLO_OBSERVER_BANNER: &str = "mcpResults.soloObserverBanner";

pub(super) fn is_solo_card(app: &AppHandle, project_id: i64, item_id: Option<&str>) -> bool {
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

// Quando o agente esquece `item_id` no `delegate`, mas o briefing cita um único card existente (ex.: "T1" ou "plano-T1"),
// vincula automaticamente a delegação a esse card para que mensagens e estados fiquem na thread correta.
fn infer_unique_card_id(app: &AppHandle, project_id: i64, brief: &BriefFields) -> Option<String> {
    let state = app.state::<DbState>();
    let db = state.require().ok()?;
    let keys = db.active_card_keys(project_id).ok()?;
    if keys.is_empty() {
        return None;
    }
    let haystack = format!(
        "{} {} {}",
        brief.what.as_deref().unwrap_or(""),
        brief.why.as_deref().unwrap_or(""),
        brief.task
    );
    let tokens: std::collections::HashSet<&str> = haystack
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .filter(|tok| !tok.is_empty())
        .map(|tok| tok.strip_prefix("plano-").unwrap_or(tok))
        .collect();
    let mut matched: Option<String> = None;
    for (id, public_id) in keys {
        let hit = tokens.contains(id.as_str()) || public_id.as_deref().is_some_and(|pub_id| tokens.contains(pub_id));
        if hit {
            if matched.is_some() {
                return None;
            }
            matched = Some(id);
        }
    }
    matched
}

// Substituir não ocupa vaga nova; o teto é só de pedidos de trabalho, para um aviso não tomar a vaga de uma delegação.
pub(super) fn check_delegation_room(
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

pub(super) fn delegation_registered(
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

pub(super) const KIND_INVALID: &str = "mcpResults.delegationKindInvalid";

pub(super) const EVENT_INVALID: &str = "mcpResults.delegationEventInvalid";

pub(super) const CHOICE_ALLOWED: &str = "mcpResults.choiceAllowed";

pub(super) const ITEM_NOT_IN_BACKLOG: &str = "mcpResults.itemNotInBacklog";

pub(super) const DELEGATION_UNKNOWN_AGENT: &str = "mcpResults.delegationUnknownAgent";

pub(super) const DELEGATION_SOLO_CARD: &str = "mcpResults.delegationSoloCard";

pub(super) fn optional_choice<'a>(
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
pub(super) fn check_item(
    app: &AppHandle,
    project_id: i64,
    item: Option<&str>,
) -> Result<(), String> {
    let locale = crate::i18n::locale_from_app(app);
    let Some(item) = item.map(str::trim).filter(|item| !item.is_empty()) else {
        return Ok(());
    };
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    let keys = db
        .active_card_keys(project_id)
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    if keys.iter().any(|(id, _)| id == item) {
        Ok(())
    } else {
        Err(format(
            locale_from_app(app),
            ITEM_NOT_IN_BACKLOG,
            &[("item", item)],
        ))
    }
}
