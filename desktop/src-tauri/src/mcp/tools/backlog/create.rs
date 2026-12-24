use super::super::super::registry::Binding;
use super::super::coordination::orchestration_snapshot;
use super::super::refusal_or_system;
use super::super::ToolText;
use super::super::MAX_TITLE_CHARS;
use super::super::SYSTEM_FAILURE;
use super::super::TITLE_TOO_LONG;
use super::args::CreateArgs;
use super::moves::apply;
use super::texts::{format, text};
use crate::agents::Agent;
use crate::agents::AgentRegistry;
use crate::agents::Team;
use crate::db::CardOperation;
use crate::db::CardResponsible;
use crate::db::DbState;
use crate::db::OrchestrationSnapshot;
use crate::i18n::{locale_from_app, Locale};
use crate::orchestration::snapshot::find_team;
use crate::orchestration::snapshot::team_leader;
use crate::orchestration::snapshot::team_leaders;
use crate::orchestration::snapshot::TeamLeader;
use tauri::AppHandle;
use tauri::Manager;

pub(in crate::mcp::tools) fn ensure_title_length(
    locale: Locale,
    title: &str,
) -> Result<(), String> {
    if title.trim().chars().count() > MAX_TITLE_CHARS {
        return Err(TITLE_TOO_LONG.get(locale).to_string());
    }
    Ok(())
}

pub(in crate::mcp::tools) fn create_card(
    app: &AppHandle,
    binding: &Binding,
    args: CreateArgs,
) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    ensure_title_length(locale, &args.title)?;
    let responsible = if binding.agent == Agent::ember() {
        ember_card_responsible(app, binding.project_id, args.flow.as_deref())?
    } else {
        None
    };
    apply(
        app,
        binding,
        CardOperation::Create {
            title: args.title,
            description: args.description,
            priority: args.priority,
            responsible,
        },
    )
}

pub(super) fn leaders_text(locale: Locale, leaders: &[TeamLeader], team: &Team) -> String {
    leaders
        .iter()
        .map(|entry| {
            format(
                locale,
                "leaderOf",
                &[
                    ("team", &entry.team_name),
                    ("leader", &team.name_of(&entry.leader).to_string()),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

pub(super) fn leaders_or_none(locale: Locale, context: &LeaderContext) -> String {
    let leaders = context.leaders();
    if leaders.is_empty() {
        text(locale, "none")
    } else {
        leaders_text(locale, &leaders, &context.team)
    }
}

// Sem nenhum flow com líder disponível o Ember cria o card para si, como antes dos flows.
pub(super) fn ember_card_responsible(
    app: &AppHandle,
    project_id: i64,
    requested: Option<&str>,
) -> Result<Option<CardResponsible>, String> {
    let locale = locale_from_app(app);
    let Some(context) = LeaderContext::load(app, project_id)? else {
        return Ok(None);
    };
    let requested = requested.map(str::trim).filter(|team| !team.is_empty());
    let Some(requested) = requested else {
        let leaders = context.leaders();
        return match leaders.len() {
            0 => Ok(None),
            // Quando só há um flow com líder disponível, usa ele automaticamente em vez de falhar em lote.
            1 => {
                let entry = leaders.into_iter().next().unwrap();
                Ok(Some(CardResponsible {
                    leader_name: context.team.name_of(&entry.leader).to_string(),
                    team_name: entry.team_name,
                    leader: entry.leader,
                }))
            }
            _ => Err(format(
                locale,
                "teamRequired",
                &[("leaders", &leaders_text(locale, &leaders, &context.team))],
            )),
        };
    };
    let Some(orch_team) = find_team(&context.snapshot, requested) else {
        let teams: Vec<String> = context
            .snapshot
            .teams
            .iter()
            .map(|team| format!("{} ({})", team.id, team.name))
            .collect();
        return Err(format(
            locale,
            "teamNotFound",
            &[("requested", requested), ("teams", &teams.join(", "))],
        ));
    };
    let Some(entry) = team_leader(&context.snapshot, orch_team, &context.team, &context.paused)
    else {
        return Err(format(
            locale,
            "teamWithoutLeader",
            &[
                ("team", &orch_team.name),
                ("leaders", &leaders_or_none(locale, &context)),
            ],
        ));
    };
    Ok(Some(CardResponsible {
        leader_name: context.team.name_of(&entry.leader).to_string(),
        team_name: entry.team_name,
        leader: entry.leader,
    }))
}

// Mapa global, elenco e pausas do projeto da troca: tudo o que a regra de líder disponível lê.
pub(super) struct LeaderContext {
    snapshot: OrchestrationSnapshot,
    team: Team,
    paused: Vec<Agent>,
}

impl LeaderContext {
    // Sem banco ou sem flows cadastrados não há líder a exigir.
    fn load(app: &AppHandle, project_id: i64) -> Result<Option<Self>, String> {
        let locale = crate::i18n::locale_from_app(app);
        let Some(snapshot) = orchestration_snapshot(app)? else {
            return Ok(None);
        };
        if snapshot.teams.is_empty() {
            return Ok(None);
        }
        let team = app
            .state::<AgentRegistry>()
            .team()
            .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
        let state = app.state::<DbState>();
        let db = state
            .require()
            .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
        let paused = db
            .project_paused_agents(project_id)
            .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
        Ok(Some(Self {
            snapshot,
            team,
            paused,
        }))
    }

    fn leaders(&self) -> Vec<TeamLeader> {
        team_leaders(&self.snapshot, &self.team, &self.paused)
    }
}

// O Ember só delega a líderes; o card sem responsável de verdade passa ao líder escolhido.
pub(in crate::mcp::tools) fn ember_delegation_to_leader(
    app: &AppHandle,
    binding: &Binding,
    helper: &Agent,
    item_id: Option<&str>,
) -> Result<(), String> {
    let locale = locale_from_app(app);
    let Some(context) = LeaderContext::load(app, binding.project_id)? else {
        return Ok(());
    };
    let leaders = context.leaders();
    if leaders.is_empty() {
        return Ok(());
    }
    if !leaders.iter().any(|entry| entry.leader == *helper) {
        return Err(format(
            locale,
            "notTeamLeader",
            &[
                ("name", &context.team.name_of(helper).to_string()),
                ("leaders", &leaders_text(locale, &leaders, &context.team)),
            ],
        ));
    }
    let Some(item) = item_id else {
        return Ok(());
    };
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    db.set_backlog_responsible(
        binding.project_id,
        item,
        helper,
        &context.team,
        Some(&binding.agent),
    )
    .map(|_| ())
    .map_err(|error| refusal_or_system(locale, &error))
}
