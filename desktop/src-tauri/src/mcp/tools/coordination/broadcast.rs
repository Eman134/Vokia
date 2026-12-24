use super::super::super::registry::Binding;
use super::super::super::slot::{Delegation, DelegationIntent};
use super::super::{ToolText, SYSTEM_FAILURE};
use super::delegate::{missing_card_provider, register_delegation};
use super::snapshot::orchestration_snapshot;
use crate::agents::{Agent, Team};
use crate::db::DbState;
use crate::i18n::{format, locale_from_app, text};
use crate::orchestrator::delegation_brief::{role_summary, BriefFields};
use tauri::{AppHandle, Manager};

const BROADCAST_EMBER_ONLY: &str = "mcpResults.broadcastEmberOnly";
const BROADCAST_NO_TARGETS: &str = "mcpResults.broadcastNoTargets";
const BROADCAST_REGISTERED: &str = "mcpResults.broadcastRegistered";
const BROADCAST_SKIPPED: &str = "mcpResults.broadcastSkipped";

// O pedido é da pessoa a cada agente, não uma etapa do flow: não passa pelo líder, não segue as setas
// e não consome o teto por resposta, que existe para conter distribuição de trabalho.
pub(super) fn delegate_to_everyone(
    app: &AppHandle,
    binding: &Binding,
    team: &Team,
    brief: BriefFields,
    intent: DelegationIntent,
) -> ToolText {
    let locale = locale_from_app(app);
    if binding.agent != Agent::ember() {
        return Err(text(locale, BROADCAST_EMBER_ONLY).to_string());
    }
    let paused = app
        .state::<DbState>()
        .require()
        .and_then(|db| db.project_paused_agents(binding.project_id))
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    let needs_provider = intent.item_id.is_some() && !intent.notify;
    let (targets, skipped): (Vec<&Agent>, Vec<&Agent>) = team.everyone().partition(|agent| {
        !paused.contains(agent)
            && !(needs_provider && missing_card_provider(app, team, agent).is_some())
    });
    if targets.is_empty() {
        return Err(text(locale, BROADCAST_NO_TARGETS).to_string());
    }
    let snapshot = orchestration_snapshot(app)?;
    let mut slot = binding.slot.lock();
    for target in &targets {
        let request = if intent.notify {
            brief.task.clone()
        } else {
            let role = role_summary(app, team, snapshot.as_ref(), target);
            brief.render(&role, intent.kind.as_deref(), intent.item_id.as_deref())
        };
        register_delegation(
            &mut slot.delegations,
            Delegation {
                agent: (*target).clone(),
                request,
                intent: intent.clone(),
            },
        );
    }
    let mut reply = format(
        locale,
        BROADCAST_REGISTERED,
        &[
            ("count", &targets.len().to_string()),
            ("agents", &names(team, &targets)),
        ],
    );
    if !skipped.is_empty() {
        reply.push('\n');
        reply.push_str(&format(
            locale,
            BROADCAST_SKIPPED,
            &[("agents", &names(team, &skipped))],
        ));
    }
    Ok(reply)
}

fn names(team: &Team, agents: &[&Agent]) -> String {
    agents
        .iter()
        .map(|agent| team.name_of(agent))
        .collect::<Vec<_>>()
        .join(", ")
}
