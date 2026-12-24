use super::super::project_context::ProjectChoices;
use super::tool_hints::ToolPromptMode;
use crate::agents::join_items;
use crate::agents::Agent;
use crate::agents::Team;
use crate::db::OrchestrationSnapshot;
use crate::i18n::format;
use crate::i18n::Locale;
use crate::i18n::TextKey;
use crate::orchestration::snapshot::team_outlines;
use crate::orchestration::snapshot::TeamOutline;
use serde_json::Value;

pub(super) const MAESTRO_VOKIA_CLI_COMMANDS: TextKey = TextKey("prompts.maestroVokiaCliCommands");

pub(super) const NO_TEAM_MEMBERS: TextKey = TextKey("prompts.noTeamMembers");

pub(super) const NO_AVAILABLE_LEADER: TextKey = TextKey("prompts.noAvailableLeader");

pub(super) const MAESTRO_TEAM_RULE_MANUAL_TRIAGE: TextKey =
    TextKey("prompts.maestroTeamRuleManualTriage");

pub(super) const MAESTRO_TEAM_RULE_AUTO_TRIAGE: TextKey =
    TextKey("prompts.maestroTeamRuleAutoTriage");

pub(super) const MAESTRO_TEAMS_LABEL: TextKey = TextKey("prompts.maestroTeamsLabel");

pub(super) const NO_PROJECT_TEXT: TextKey = TextKey("prompts.noProjectText");

pub(super) const MAESTRO_APP_COMMANDS_VOKIA_CLI: TextKey =
    TextKey("prompts.maestroAppCommandsVokiaCli");

pub(super) const MAESTRO_APP_COMMANDS_MCP: TextKey = TextKey("prompts.maestroAppCommandsMcp");

pub(super) const MAESTRO_COMMANDS_LABEL: TextKey = TextKey("prompts.maestroCommandsLabel");

pub(super) const MAESTRO_PROJECTS_LABEL: TextKey = TextKey("prompts.maestroProjectsLabel");

pub(super) const MAESTRO_PINNED_LABEL: TextKey = TextKey("prompts.maestroPinnedLabel");

pub(super) const MAESTRO_PROJECT_RULE: TextKey = TextKey("prompts.maestroProjectRule");

pub(super) const BROADCAST_RULE: TextKey = TextKey("prompts.broadcastRule");

pub(super) const MAESTRO_INSTRUCTIONS_MANUAL_TRIAGE: TextKey =
    TextKey("prompts.maestroInstructionsManualTriage");

pub(super) const MAESTRO_INSTRUCTIONS_AUTO_TRIAGE: TextKey =
    TextKey("prompts.maestroInstructionsAutoTriage");

// Ember orquestra o programa: as instruções fixas vêm sempre, e os comandos vêm do registro real de ferramentas.
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn maestro_role(
    base: &str,
    tools: &[Value],
    choices: &ProjectChoices,
    orchestration: Option<&OrchestrationSnapshot>,
    team: &Team,
    paused: &[Agent],
    tool_mode: ToolPromptMode,
    auto_triage: bool,
    locale: Locale,
) -> String {
    let no_project = NO_PROJECT_TEXT.get(locale);
    let pinned = choices.pinned.as_deref().unwrap_or(no_project);
    let labels = if choices.labels.is_empty() {
        no_project.to_string()
    } else {
        join_items(&choices.labels)
    };
    let projects = format!(
        "{} {pinned}. {} {labels}.",
        MAESTRO_PINNED_LABEL.get(locale),
        MAESTRO_PROJECTS_LABEL.get(locale)
    );
    let teams = maestro_teams_text(orchestration, team, paused, auto_triage, locale)
        .map(|text| format!(" {text}"))
        .unwrap_or_default();
    let cli_hint = match tool_mode {
        ToolPromptMode::Mcp => MAESTRO_APP_COMMANDS_MCP.get(locale),
        ToolPromptMode::VokiaCli => MAESTRO_APP_COMMANDS_VOKIA_CLI.get(locale),
        ToolPromptMode::None => "",
    };
    let instructions = if auto_triage {
        MAESTRO_INSTRUCTIONS_AUTO_TRIAGE.get(locale)
    } else {
        MAESTRO_INSTRUCTIONS_MANUAL_TRIAGE.get(locale)
    };
    // No CLI o envio a todos já está na linha do delegate; sem ferramentas, a delegação em texto só alcança um agente por vez.
    let broadcast = match tool_mode {
        ToolPromptMode::Mcp => format!(" {}", BROADCAST_RULE.get(locale)),
        ToolPromptMode::VokiaCli | ToolPromptMode::None => String::new(),
    };
    let head = format!(
        "{base} {instructions}{broadcast} {} {projects}{teams}{cli_hint}",
        MAESTRO_PROJECT_RULE.get(locale)
    );
    // O servidor MCP já entrega o schema das ferramentas; no CLI vai só o catálogo compacto das essenciais.
    match tool_mode {
        ToolPromptMode::Mcp => return head,
        ToolPromptMode::VokiaCli => {
            return format!(
                "{head} {}\n{}",
                MAESTRO_COMMANDS_LABEL.get(locale),
                MAESTRO_VOKIA_CLI_COMMANDS.get(locale)
            );
        }
        ToolPromptMode::None => {}
    }
    let commands: Vec<String> = tools.iter().filter_map(command_line).collect();
    if commands.is_empty() {
        return head;
    }
    format!(
        "{head} {}\n{}",
        MAESTRO_COMMANDS_LABEL.get(locale),
        commands.join("\n")
    )
}

// Sem flows cadastrados a seção não existe e o Ember segue só com a regra de projeto.
pub(super) fn maestro_teams_text(
    orchestration: Option<&OrchestrationSnapshot>,
    team: &Team,
    paused: &[Agent],
    auto_triage: bool,
    locale: Locale,
) -> Option<String> {
    let outlines = team_outlines(orchestration?, team, paused);
    if outlines.teams.is_empty() {
        return None;
    }
    let lines: Vec<String> = outlines
        .teams
        .iter()
        .map(|item| maestro_team_line(item, locale))
        .collect();
    let team_rule = if auto_triage {
        MAESTRO_TEAM_RULE_AUTO_TRIAGE.get(locale)
    } else {
        MAESTRO_TEAM_RULE_MANUAL_TRIAGE.get(locale)
    };
    Some(format!(
        "{}\n{}\n{team_rule}",
        MAESTRO_TEAMS_LABEL.get(locale),
        lines.join("\n")
    ))
}

pub(super) fn maestro_team_line(team: &TeamOutline, locale: Locale) -> String {
    let leader = team
        .leader
        .as_deref()
        .unwrap_or(NO_AVAILABLE_LEADER.get(locale));
    let description = match &team.instructions {
        Some(instructions) => format(
            locale,
            "prompts.maestroTeamInstructions",
            &[("instructions", instructions)],
        ),
        None => {
            let members: Vec<String> = team
                .members
                .iter()
                .map(|member| {
                    format(
                        locale,
                        "prompts.maestroTeamMemberItem",
                        &[
                            ("name", &member.name),
                            ("role", &member.role),
                            ("layer", &member.layer.to_string()),
                            ("layerKind", &member.layer_kind.to_string()),
                        ],
                    )
                })
                .collect();
            let members = if members.is_empty() {
                NO_TEAM_MEMBERS.get(locale).to_string()
            } else {
                join_items(&members)
            };
            format(
                locale,
                "prompts.maestroTeamMembers",
                &[("members", &members)],
            )
        }
    };
    format(
        locale,
        "prompts.maestroTeamLine",
        &[
            ("id", &team.id.to_string()),
            ("name", &team.name),
            ("leader", leader),
            ("description", &description),
        ],
    )
}

pub(super) fn command_line(tool: &Value) -> Option<String> {
    Some(format!(
        "- {}: {}",
        tool.get("name")?.as_str()?,
        tool.get("description")?.as_str()?
    ))
}
