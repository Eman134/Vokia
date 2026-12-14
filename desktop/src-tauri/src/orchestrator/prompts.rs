use crate::agents::{join_items, Agent, AgentProfile, Team};
use crate::db::OrchestrationSnapshot;
use crate::i18n::{format, Locale, TextKey};
use crate::task::{
    Cache, Rule, Scope, TaskDefinition, Variable, CONVERSATION_ITEMS, CONVERSATION_VAR,
    RECOVERY_CONVERSATION_ITEMS,
};

use super::project_context::{project_rule, ProjectChoices};
use super::turns::NO_CONVERSATION;
use crate::mcp::{ToolScope, MAX_DELEGATIONS_PER_REPLY};
use crate::orchestration::snapshot::{leader_of, team_outlines, LayerContext, TeamOutline};
use crate::plan_proposal::plan_protocol_hint;
use crate::roles::Role;
use serde_json::Value;

const MAESTRO_INSTRUCTIONS_AUTO_TRIAGE: TextKey = TextKey("prompts.maestroInstructionsAutoTriage");
const MAESTRO_INSTRUCTIONS_MANUAL_TRIAGE: TextKey = TextKey("prompts.maestroInstructionsManualTriage");
const MAESTRO_PROJECT_RULE: TextKey = TextKey("prompts.maestroProjectRule");
const MAESTRO_PINNED_LABEL: TextKey = TextKey("prompts.maestroPinnedLabel");
const MAESTRO_PROJECTS_LABEL: TextKey = TextKey("prompts.maestroProjectsLabel");
const MAESTRO_COMMANDS_LABEL: TextKey = TextKey("prompts.maestroCommandsLabel");
const MAESTRO_APP_COMMANDS_MCP: TextKey = TextKey("prompts.maestroAppCommandsMcp");
const MAESTRO_APP_COMMANDS_VOKIA_CLI: TextKey = TextKey("prompts.maestroAppCommandsVokiaCli");
const NO_PROJECT_TEXT: TextKey = TextKey("prompts.noProjectText");
const CRITERIA_LABEL: TextKey = TextKey("prompts.criteriaLabel");
const MAESTRO_TEAMS_LABEL: TextKey = TextKey("prompts.maestroTeamsLabel");
const MAESTRO_TEAM_RULE_AUTO_TRIAGE: TextKey = TextKey("prompts.maestroTeamRuleAutoTriage");
const MAESTRO_TEAM_RULE_MANUAL_TRIAGE: TextKey = TextKey("prompts.maestroTeamRuleManualTriage");
const NO_AVAILABLE_LEADER: TextKey = TextKey("prompts.noAvailableLeader");
const NO_TEAM_MEMBERS: TextKey = TextKey("prompts.noTeamMembers");
const GROUNDING_RULE: TextKey = TextKey("prompts.groundingRule");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ToolPromptMode {
    None,
    Mcp,
    VokiaCli,
}

const PROMPT_RULES: TextKey = TextKey("prompts.promptRules");
const DELEGATION_RULE: TextKey = TextKey("prompts.delegationRule");
const CARD_RULE: TextKey = TextKey("prompts.cardRule");
const DECISION_RULE: TextKey = TextKey("prompts.decisionRule");
const PROMPT_RULES_TOOLS: TextKey = TextKey("prompts.promptRulesTools");
const PROMPT_RULES_NO_VARS: TextKey = TextKey("prompts.promptRulesNoVars");
const PROMPT_RULES_NO_VARS_MCP: TextKey = TextKey("prompts.promptRulesNoVarsMcp");
const PROMPT_RULES_NO_VARS_VOKIA_CLI: TextKey = TextKey("prompts.promptRulesNoVarsVokiaCli");
const MAESTRO_VOKIA_CLI_COMMANDS: TextKey = TextKey("prompts.maestroVokiaCliCommands");
const TOOLS_RULE: TextKey = TextKey("prompts.toolsRule");
const ADMIN_TOOLS_RULE: TextKey = TextKey("prompts.adminToolsRule");
const DELEGATION_TOOL_RULE: &str = "prompts.delegationToolRule";
const COORDINATION_RULE: TextKey = TextKey("prompts.coordinationRule");
const PROMPT_RULES_VOKIA_CLI: TextKey = TextKey("prompts.promptRulesVokiaCli");
const TOOLS_RULE_VOKIA_CLI: TextKey = TextKey("prompts.toolsRuleVokiaCli");
const DELEGATION_TOOL_RULE_VOKIA_CLI: &str = "prompts.delegationToolRuleVokiaCli";
const COORDINATION_RULE_VOKIA_CLI: TextKey = TextKey("prompts.coordinationRuleVokiaCli");
const STAGE_REPORT_RULE: TextKey = TextKey("prompts.stageReportRule");
const STAGE_REPORT_RULE_VOKIA_CLI: TextKey = TextKey("prompts.stageReportRuleVokiaCli");
const WEB_SEARCH_HINT_MCP: TextKey = TextKey("prompts.webSearchHintMcp");
const FIRECRAWL_HINT_VOKIA_CLI: TextKey = TextKey("prompts.firecrawlHintVokiaCli");
const SHELL_TOOL_HINT_MCP: TextKey = TextKey("prompts.shellToolHintMcp");
const WEB_SEARCH_HINT_VOKIA_CLI: TextKey = TextKey("prompts.webSearchHintVokiaCli");
const INSTRUCTION_FILES_RULE: TextKey = TextKey("prompts.instructionFilesRule");
const REJECTION_PREFIX: TextKey = TextKey("prompts.rejectionPrefix");
const REJECTION_ATTEMPTS_LEFT: &str = "prompts.rejectionAttemptsLeft";
const GOAL_CONTINUATION: &str = "prompts.goalContinuation";
const GOAL_NEXT_STEP: &str = "prompts.goalNextStep";
const ALTERNATE_INSTRUCTION: TextKey = TextKey("prompts.alternateInstruction");
const NO_NAMES: TextKey = TextKey("prompts.noNames");
const CHANNEL_NOTE_PREFIX: TextKey = TextKey("prompts.channelNotePrefix");
const NO_VARIABLES: &str = "- none";
const GLOBAL_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.globalInstructionsLabel");
const ROLE_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.roleInstructionsLabel");
const ROLE_SOURCE_RULE: TextKey = TextKey("prompts.roleSourceRule");
const LAYER_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.layerInstructionsLabel");
const AGENT_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.agentInstructionsLabel");
const EXTRA_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.extraInstructionsLabel");
const INTERPRETER_INTRO: TextKey = TextKey("prompts.interpreterIntro");
const INTERPRETER_FIELDS: TextKey = TextKey("prompts.interpreterFields");
const EXAMPLES_LABEL: TextKey = TextKey("prompts.examplesLabel");
const TEAMS_LABEL: TextKey = TextKey("prompts.teamsLabel");
const UNASSIGNED_LABEL: TextKey = TextKey("prompts.unassignedLabel");
const ROSTER_LABEL: TextKey = TextKey("prompts.rosterLabel");
const NO_LEADER: TextKey = TextKey("prompts.noLeader");
const NO_MEMBERS: TextKey = TextKey("prompts.noMembers");
const LEADER_TOKEN: &str = "<leader>";
const OTHER_TOKEN: &str = "<other>";
const EXAMPLE_ALTERNATE_COUNT: TextKey = TextKey("prompts.exampleAlternateCount");
const EXAMPLE_ALTERNATE_ANIMAL: TextKey = TextKey("prompts.exampleAlternateAnimal");
const EXAMPLE_SINGLE: TextKey = TextKey("prompts.exampleSingle");
const EXAMPLE_TARGET_COUNT: TextKey = TextKey("prompts.exampleTargetCount");
const EXAMPLE_TARGET_REPORT: TextKey = TextKey("prompts.exampleTargetReport");
const GOAL_VERIFIER_ROLE_TEXT: TextKey = TextKey("prompts.goalVerifierRole");

pub(super) fn rejection_prefix(locale: Locale) -> &'static str {
    REJECTION_PREFIX.get(locale)
}

pub(super) fn rejection_attempts_left(left: u32, locale: Locale) -> String {
    format(locale, REJECTION_ATTEMPTS_LEFT, &[("left", &left.to_string())])
}

pub(super) fn goal_continuation(reason: &str, next: &str, left: u32, locale: Locale) -> String {
    let next_step = if next.is_empty() {
        String::new()
    } else {
        format(locale, GOAL_NEXT_STEP, &[("next", next)])
    };
    format(
        locale,
        GOAL_CONTINUATION,
        &[("reason", reason), ("next", &next_step), ("left", &left.to_string())],
    )
}

pub(super) fn alternate_instruction(locale: Locale) -> &'static str {
    ALTERNATE_INSTRUCTION.get(locale)
}

pub(super) fn no_names(locale: Locale) -> &'static str {
    NO_NAMES.get(locale)
}

pub(super) fn general_channel_note(locale: Locale) -> String {
    format!("{}geral.", CHANNEL_NOTE_PREFIX.get(locale))
}

pub(super) fn goal_verifier_role(locale: Locale) -> &'static str {
    GOAL_VERIFIER_ROLE_TEXT.get(locale)
}

// Exemplos com dois agentes reais (líder e o primeiro outro do elenco); sem outro agente, a alternância não aparece.
pub(super) fn interpreter_role(
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
    registered_role: Option<&Role>,
    locale: Locale,
) -> String {
    let leader = leader_of(orchestration);
    let leader_name = team.name_of(&leader);
    let other = team.profiles().iter().find(|profile| profile.id != leader);
    let other_name = other.map_or(leader_name, |profile| profile.name.as_str());
    let mut examples = Vec::new();
    if other.is_some() {
        examples.extend([
            EXAMPLE_ALTERNATE_COUNT.get(locale),
            EXAMPLE_ALTERNATE_ANIMAL.get(locale),
        ]);
    }
    examples.extend([
        EXAMPLE_SINGLE.get(locale),
        EXAMPLE_TARGET_COUNT.get(locale),
        EXAMPLE_TARGET_REPORT.get(locale),
    ]);
    let examples: Vec<String> = examples
        .into_iter()
        .map(|example| {
            example
                .replace(LEADER_TOKEN, leader_name)
                .replace(OTHER_TOKEN, other_name)
        })
        .collect();
    let intro = INTERPRETER_INTRO.get(locale).replace(LEADER_TOKEN, leader_name);
    let role_section = role_instructions(registered_role, locale);
    format!(
        "{}{} {} {} {}. {role_section}{}",
        intro,
        INTERPRETER_FIELDS.get(locale),
        team_map_text(team, orchestration, locale),
        EXAMPLES_LABEL.get(locale),
        examples.join(". "),
        ROLE_SOURCE_RULE.get(locale),
    )
}

// Sem times cadastrados, o interpretador vê só o elenco (o líder já está na introdução).
fn team_map_text(
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
    locale: Locale,
) -> String {
    let Some(snapshot) = orchestration else {
        return roster_text(team, locale);
    };
    let outlines = team_outlines(snapshot, team, &[]);
    if outlines.teams.is_empty() {
        return roster_text(team, locale);
    }
    let teams: Vec<String> = outlines
        .teams
        .iter()
        .map(|item| team_text(item, locale))
        .collect();
    let mut text = format!("{} {}.", TEAMS_LABEL.get(locale), teams.join("; "));
    if !outlines.unassigned.is_empty() {
        text.push_str(&format!(
            " {} {}.",
            UNASSIGNED_LABEL.get(locale),
            join_items(&outlines.unassigned)
        ));
    }
    text
}

fn team_text(team: &TeamOutline, locale: Locale) -> String {
    let leader = team.leader.as_deref().unwrap_or(NO_LEADER.get(locale));
    if let Some(instructions) = &team.instructions {
        return format(
            locale,
            "prompts.teamWithInstructions",
            &[("name", &team.name), ("leader", leader), ("instructions", instructions)],
        );
    }
    let members: Vec<String> = team
        .members
        .iter()
        .map(|member| format!("{} ({})", member.name, member.layer))
        .collect();
    let members = if members.is_empty() {
        NO_MEMBERS.get(locale).to_string()
    } else {
        join_items(&members)
    };
    format(
        locale,
        "prompts.teamWithMembers",
        &[("name", &team.name), ("leader", leader), ("members", &members)],
    )
}

// Sem times cadastrados a seção não existe e o Ember segue só com a regra de projeto.
fn maestro_teams_text(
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

fn maestro_team_line(team: &TeamOutline, locale: Locale) -> String {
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
            format(locale, "prompts.maestroTeamMembers", &[("members", &members)])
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

fn roster_text(team: &Team, locale: Locale) -> String {
    let items: Vec<String> = team
        .profiles()
        .iter()
        .map(|profile| format!("{} ({})", profile.name, profile.role))
        .collect();
    format!("{} {}.", ROSTER_LABEL.get(locale), join_items(&items))
}

pub(super) struct StepPrompts {
    pub(super) opening: String,
    pub(super) follow_up: String,
    pub(super) minimal: String,
}

impl StepPrompts {
    pub(super) fn build(
        cache: &Cache,
        definition: &TaskDefinition,
        agent: &Agent,
        instruction: &str,
        tool_mode: ToolPromptMode,
        card: Option<&str>,
        locale: Locale,
    ) -> Self {
        let follow_up_instruction =
            super::delegation_brief::strip_resume_redundant_sections(instruction);
        let prompt = |conversation_items, with_request, step_instruction| {
            step_prompt(
                cache,
                definition,
                agent,
                step_instruction,
                conversation_items,
                with_request,
                tool_mode,
                card,
                locale,
            )
        };
        Self {
            opening: prompt(CONVERSATION_ITEMS, true, instruction),
            follow_up: prompt(NO_CONVERSATION, false, &follow_up_instruction),
            minimal: prompt(RECOVERY_CONVERSATION_ITEMS, true, instruction),
        }
    }

    // O modo do projeto muda entre turnos da mesma sessão: a nota vai em cada turno, não no papel fixo.
    pub(super) fn with_note(self, note: Option<&str>) -> Self {
        let Some(note) = note else {
            return self;
        };
        let append = |prompt: String| format!("{prompt}\n\n{note}");
        Self {
            opening: append(self.opening),
            follow_up: append(self.follow_up),
            minimal: append(self.minimal),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_prompt(
    cache: &Cache,
    definition: &TaskDefinition,
    agent: &Agent,
    instruction: &str,
    conversation_items: usize,
    with_request: bool,
    tool_mode: ToolPromptMode,
    card: Option<&str>,
    locale: Locale,
) -> String {
    let has_variables = !definition.variables.is_empty()
        || cache
            .visible_to(agent)
            .into_iter()
            .any(|variable| variable.name != CONVERSATION_VAR);
    // Pedido simples: o objetivo é o próprio pedido, então não repete nem abre bloco de variáveis vazio.
    let plain_request = !has_variables && definition.objetivo.trim() == instruction.trim();
    let mut sections = Vec::new();
    if !plain_request {
        sections.push(format!("goal: {}", definition.objetivo));
    }
    if let Some(request) = cache.long_request().filter(|_| with_request) {
        sections.push(format!("original_request:\n{request}"));
    }
    // A sessão que já abriu com o card não o recebe de novo; quem precisar do estado atual chama read_card.
    if let Some(card) = card.filter(|_| with_request) {
        sections.push(format!("card:\n{card}"));
    }
    if has_variables {
        sections.push(format!(
            "variables:\n{}",
            variables_listing(cache, agent)
        ));
    }
    let conversation = cache.recent_conversation(conversation_items);
    if !conversation.is_empty() {
        let entries: Vec<String> = conversation
            .into_iter()
            .map(|entry| format!("- {entry}"))
            .collect();
        sections.push(format!("conversation:\n{}", entries.join("\n")));
    }
    let label = if plain_request { "request" } else { "instruction" };
    sections.push(format!("{label}: {instruction}"));
    if !with_request {
        return sections.join("\n");
    }
    let rules = match (has_variables, tool_mode) {
        (true, ToolPromptMode::Mcp) => PROMPT_RULES_TOOLS.get(locale),
        (true, ToolPromptMode::VokiaCli) => PROMPT_RULES_VOKIA_CLI.get(locale),
        (true, ToolPromptMode::None) => PROMPT_RULES.get(locale),
        (false, ToolPromptMode::Mcp) => PROMPT_RULES_NO_VARS_MCP.get(locale),
        (false, ToolPromptMode::VokiaCli) => PROMPT_RULES_NO_VARS_VOKIA_CLI.get(locale),
        (false, ToolPromptMode::None) => PROMPT_RULES_NO_VARS.get(locale),
    };
    sections.push(rules.to_string());
    sections.join("\n")
}

pub(crate) fn variables_listing(cache: &Cache, agent: &Agent) -> String {
    let lines: Vec<String> = cache
        .visible_to(agent)
        .into_iter()
        .filter(|variable| variable.name != CONVERSATION_VAR)
        .map(describe_variable)
        .collect();
    if lines.is_empty() {
        NO_VARIABLES.to_string()
    } else {
        lines.join("\n")
    }
}

fn describe_variable(variable: &Variable) -> String {
    let read_only = if variable.rule == Rule::ReadOnly {
        ", ro"
    } else {
        ""
    };
    format!(
        "- {} ({}, {}{read_only}): {}",
        variable.name,
        variable.value.type_label(),
        scope_label(variable.scope),
        variable.value.display()
    )
}

fn scope_label(scope: Scope) -> &'static str {
    match scope {
        Scope::Private => "priv",
        Scope::Team => "shared",
    }
}

// Ember orquestra o programa: as instruções fixas vêm sempre, e os comandos vêm do registro real de ferramentas.
#[allow(clippy::too_many_arguments)]
pub(super) fn maestro_role(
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
    let head = format!(
        "{base} {instructions} {} {projects}{teams}{cli_hint}",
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

fn command_line(tool: &Value) -> Option<String> {
    Some(format!(
        "- {}: {}",
        tool.get("name")?.as_str()?,
        tool.get("description")?.as_str()?
    ))
}

pub(super) fn web_search_prompt_hint(
    tool_mode: ToolPromptMode,
    has_native_web_search: bool,
    web_search_configured: bool,
    locale: Locale,
) -> &'static str {
    if has_native_web_search || !web_search_configured {
        return "";
    }
    match tool_mode {
        ToolPromptMode::Mcp => WEB_SEARCH_HINT_MCP.get(locale),
        ToolPromptMode::VokiaCli => WEB_SEARCH_HINT_VOKIA_CLI.get(locale),
        ToolPromptMode::None => "",
    }
}

// No MCP a ferramenta `firecrawl` já se descreve em tools/list; só a CLI precisa do lembrete.
pub(super) fn firecrawl_prompt_hint(tool_mode: ToolPromptMode, locale: Locale) -> &'static str {
    match tool_mode {
        ToolPromptMode::VokiaCli => FIRECRAWL_HINT_VOKIA_CLI.get(locale),
        _ => "",
    }
}

pub(super) fn shell_prompt_hint(tool_mode: ToolPromptMode, shell: bool, locale: Locale) -> &'static str {
    if tool_mode == ToolPromptMode::Mcp && shell {
        SHELL_TOOL_HINT_MCP.get(locale)
    } else {
        ""
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn role_with_options(
    profile: &AgentProfile,
    registered_role: Option<&Role>,
    roster: &str,
    layer: Option<&LayerContext>,
    project_context: &str,
    tool_mode: ToolPromptMode,
    scope: ToolScope,
    global_instructions: Option<&str>,
    has_native_web_search: bool,
    web_search_configured: bool,
    locale: Locale,
) -> String {
    let base = role(
        profile,
        registered_role,
        roster,
        layer,
        project_context,
        tool_mode,
        scope,
        global_instructions,
        locale,
    );
    let hint = web_search_prompt_hint(
        tool_mode,
        has_native_web_search,
        web_search_configured,
        locale,
    );
    if hint.is_empty() {
        base
    } else {
        format!("{base}{hint}")
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn role(
    profile: &AgentProfile,
    registered_role: Option<&Role>,
    roster: &str,
    layer: Option<&LayerContext>,
    project_context: &str,
    tool_mode: ToolPromptMode,
    scope: ToolScope,
    global_instructions: Option<&str>,
    locale: Locale,
) -> String {
    let plan_hint = plan_protocol_hint(locale);
    let role_source = ROLE_SOURCE_RULE.get(locale);
    let delegation_rule = |key| {
        format(
            locale,
            key,
            &[("max", &MAX_DELEGATIONS_PER_REPLY.to_string())],
        )
    };
    // Sem o servidor MCP/Vokia CLI a sessão volta a ensinar os marcadores de texto.
    let tools_rules = match tool_mode {
        // Quem executa uma etapa não monta plano nem coordena: essas regras só pesam no prompt de quem distribui trabalho.
        ToolPromptMode::Mcp => match scope {
            ToolScope::Coordinator => format!(
                "{} {} {} {plan_hint} {} {} {role_source}",
                delegation_rule(DELEGATION_TOOL_RULE),
                COORDINATION_RULE.get(locale),
                STAGE_REPORT_RULE.get(locale),
                TOOLS_RULE.get(locale),
                ADMIN_TOOLS_RULE.get(locale),
            ),
            ToolScope::Worker => format!(
                "{} {} {} {role_source}",
                delegation_rule(DELEGATION_TOOL_RULE),
                STAGE_REPORT_RULE.get(locale),
                TOOLS_RULE.get(locale),
            ),
        },
        ToolPromptMode::VokiaCli => match scope {
            ToolScope::Coordinator => format!(
                "{} {} {} {plan_hint} {} {role_source}",
                delegation_rule(DELEGATION_TOOL_RULE_VOKIA_CLI),
                COORDINATION_RULE_VOKIA_CLI.get(locale),
                STAGE_REPORT_RULE_VOKIA_CLI.get(locale),
                TOOLS_RULE_VOKIA_CLI.get(locale),
            ),
            ToolScope::Worker => format!(
                "{} {} {} {role_source}",
                delegation_rule(DELEGATION_TOOL_RULE_VOKIA_CLI),
                STAGE_REPORT_RULE_VOKIA_CLI.get(locale),
                TOOLS_RULE_VOKIA_CLI.get(locale),
            ),
        },
        ToolPromptMode::None => format!(
            "{} {} {} {role_source}",
            DELEGATION_RULE.get(locale),
            DECISION_RULE.get(locale),
            CARD_RULE.get(locale),
        ),
    };
    let global_section = global_instructions_section(global_instructions, locale);
    let role_section = role_instructions(registered_role, locale);
    let layer_sections = layer_sections(layer, locale);
    let extra = extra_instructions(profile, locale);
    let identity = format(
        locale,
        "prompts.roleIdentity",
        &[("name", &profile.name), ("role", &profile.role)],
    );
    format!(
        "{identity}\n{}\n{global_section}{role_section}{roster} {tools_rules} {layer_sections}{extra}{} {} {project_context}",
        GROUNDING_RULE.get(locale),
        project_rule(locale),
        INSTRUCTION_FILES_RULE.get(locale),
    )
}

// Sem arquivo global (ou vazio), o prompt sai igual ao de antes.
fn global_instructions_section(text: Option<&str>, locale: Locale) -> String {
    match text.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => format!("{}: {text} ", GLOBAL_INSTRUCTIONS_LABEL.get(locale)),
        None => String::new(),
    }
}

// Papel sem descrição nem instruções não gera seção.
fn role_instructions(role: Option<&Role>, locale: Locale) -> String {
    let Some(role) = role else {
        return String::new();
    };
    let texts: Vec<&str> = [role.description.trim(), role.instructions.trim()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    if texts.is_empty() {
        return String::new();
    }
    format!(
        "{} {}: {} ",
        ROLE_INSTRUCTIONS_LABEL.get(locale),
        role.name,
        texts.join(" ")
    )
}

// Sem instruções extras, o prompt sai igual ao de antes.
fn extra_instructions(profile: &AgentProfile, locale: Locale) -> String {
    if profile.extra_instructions.is_empty() {
        return String::new();
    }
    format!(
        " {}: {}",
        EXTRA_INSTRUCTIONS_LABEL.get(locale),
        profile.extra_instructions
    )
}

// Cada seção só existe com texto; sem nenhuma, o resultado é vazio e o prompt segue igual ao de antes.
fn layer_sections(layer: Option<&LayerContext>, locale: Locale) -> String {
    let Some(layer) = layer else {
        return String::new();
    };
    let mut sections = Vec::new();
    if !layer.layer_instructions.is_empty() {
        sections.push(format!(
            "{} {}: {}",
            LAYER_INSTRUCTIONS_LABEL.get(locale),
            layer.layer_name,
            layer.layer_instructions
        ));
    }
    if !layer.agent_instructions.is_empty() {
        sections.push(format!(
            "{}: {}",
            AGENT_INSTRUCTIONS_LABEL.get(locale),
            layer.agent_instructions
        ));
    }
    if !layer.agent_criteria.is_empty() {
        sections.push(format!(
            "{} {}",
            CRITERIA_LABEL.get(locale),
            layer.agent_criteria
        ));
    }
    if let Some(rules) = &layer.map_rules {
        sections.push(rules.clone());
    }
    sections
        .iter()
        .map(|section| format!("{section} "))
        .collect()
}

pub(super) fn channel_note(
    name: &str,
    member_names: &[String],
    outside_agents: &[String],
    locale: Locale,
) -> String {
    let members = member_names.join(", ");
    let prefix = CHANNEL_NOTE_PREFIX.get(locale);
    let outside = if outside_agents.is_empty() {
        String::new()
    } else {
        format(
            locale,
            "prompts.channelNoteOutside",
            &[("outside", &outside_agents.join(", "))],
        )
    };
    format(
        locale,
        "prompts.channelNote",
        &[
            ("prefix", prefix),
            ("name", name),
            ("members", &members),
            ("outside", &outside),
        ],
    )
}

#[cfg(test)]
#[path = "prompts_tests.rs"]
mod tests;
