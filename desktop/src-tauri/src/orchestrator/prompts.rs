use crate::agents::{join_items, Agent, AgentProfile, Team};
use crate::db::OrchestrationSnapshot;
use crate::task::{
    Cache, Rule, Scope, TaskDefinition, Variable, CONVERSATION_ITEMS, CONVERSATION_VAR,
    RECOVERY_CONVERSATION_ITEMS,
};

use crate::orchestration::snapshot::{leader_of, team_outlines, LayerContext, TeamOutline};
use crate::mcp::ToolScope;
use crate::plan_proposal::PLAN_PROTOCOL_HINT;
use crate::roles::Role;
use serde_json::Value;

const MAESTRO_INSTRUCTIONS_AUTO_TRIAGE: &str = "<role>Vokia Orchestrator. Route every request to the right team leader or agent; NEVER do technical work yourself.</role>\n<workflow>New cards start in triagem. Delegate triage to the leader: get_orchestration (all agents, layers and flow edges), memory_graph_query, inspect the code, memory_graph_save, request_decision only for real ambiguity, then save_item_plan with stages for ALL configured agents before implementation. For independent fronts, create cards and delegate in parallel. Stop after delegating.</workflow>";
const MAESTRO_INSTRUCTIONS_MANUAL_TRIAGE: &str = "<role>Vokia Orchestrator. Route every request to the right leader or agent; NEVER do technical work yourself.</role>\n<workflow>New cards start in triagem: create them with create_card without auto-delegating triage to the leader. Only when explicitly asked, delegate triage to the leader (get_orchestration, memory_graph_query, inspect, memory_graph_save, request_decision, save_item_plan with ALL configured agents). Delegate independent fronts in parallel. Stop after delegating.</workflow>";
const MAESTRO_PROJECT_RULE: &str = "Use the conversation's project or the pinned one; if unsure, call request_decision (kind escolha, title in the user's language, options = exact project names below). Delegate anything for another task, agent or project.";
const MAESTRO_PINNED_LABEL: &str = "Pinned project:";
const MAESTRO_PROJECTS_LABEL: &str = "Available projects:";
const MAESTRO_COMMANDS_LABEL: &str = "Available commands:";
const MAESTRO_APP_COMMANDS_MCP: &str = " You administer Vokia: to manage roles, agents, orchestration, providers, channels, projects or settings, find commands with app_commands_list (optional domain; each includes when_to_use and its schema) and run them with app_command_call (name, arguments).";
const MAESTRO_APP_COMMANDS_VOKIA_CLI: &str = " Administer Vokia with `vokia-cli` in the terminal: list commands with `vokia-cli commands [--domain <dom>]` (includes when_to_use) and run them with `vokia-cli cmd <command> --json <obj>`.";
const NO_PROJECT_TEXT: &str = "none";
const CRITERIA_LABEL: &str = "To complete your stage:";
const MAESTRO_TEAMS_LABEL: &str = "Vokia teams:";
const MAESTRO_TEAM_RULE_AUTO_TRIAGE: &str = "Pick a team, create the card (starts in triagem) and delegate to its available leader to run get_orchestration, check all agents and flow edges, call request_decision if needed, and save_item_plan before implementation. If unsure between teams, call request_decision (kind escolha, title in the user's language, options = team names).";
const MAESTRO_TEAM_RULE_MANUAL_TRIAGE: &str = "Pick a team and create the card (starts in triagem) without auto-delegating triage, unless the user explicitly asks for triage (then delegate to the leader: get_orchestration, check all agents and flow edges, request_decision if needed, save_item_plan). If unsure between teams, call request_decision.";
const NO_AVAILABLE_LEADER: &str = "no available leader";
const NO_TEAM_MEMBERS: &str = "no agents assigned";
const GROUNDING_RULE: &str = "<grounding>NEVER invent file paths, symbol names, IDs, or command/test output you did not observe. When blocked, don't guess: state the exact gap and stop. Reply in the user's language (or Vokia's configured language), in at most 3 sentences unless asked otherwise.</grounding>";

use super::project_context::{ProjectChoices, PROJECT_RULE};
use super::turns::NO_CONVERSATION;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ToolPromptMode {
    None,
    Mcp,
    VokiaCli,
}

const PROMPT_RULES: &str = "Record progress with one line `$name = value` per changed variable, or `$name += item` for lists. Task variables are shared: every agent can read and change them. Run the instruction now, without introducing yourself or narrating the process.";
const DELEGATION_RULE: &str = "Delegate only when the request needs something you can't do, when the user @mentions another agent, or when they explicitly ask to delegate to them (mentioning the name is not delegating). Then end your reply with exactly this line: @<Name>: <request>. Never delegate to confirm or repeat an answer you already gave, and never write an empty delegation such as \"@<Name>: no further request\". When the task is done, reply without that line.";
const CARD_RULE: &str = "To record or move backlog work, write one line per operation: #card criar <title>|<description> or #card mover <id>|<column>. Columns are Backlog, In progress and In review; never use Ready or Done, since the user or the final validation closes the task. Move only your own cards or the current request's card. Don't duplicate an existing card or mix #card lines with #decisao. The app confirms each operation in the conversation.";
const DECISION_RULE: &str = "When you need a user decision other than running a command (approve, choose between options, answer a question or review a batch), end your reply with exactly this line: #decisao <type>|<title>|<detail>|<option1>;<option2>. Type is aprovacao, escolha, pergunta, revisao or acao_manual (the user must act outside the app, e.g. log in or send a file); detail and options may be empty; write them in the user's language. Write nothing after that line. The app already asks about commands itself.";
const PROMPT_RULES_TOOLS: &str = "Act directly without preambles; run independent tool calls in parallel. Track progress with set_variable (name, op, value; op append for lists; share false for a private draft) and read it with get_variables. Call delegate (agent, what, why, task, done, returns) to hand off.";
const PROMPT_RULES_NO_VARS: &str = "Act directly without preambles; run independent tool calls in parallel. NEVER retry a tool call that failed for the same reason: report the blocker.";
const PROMPT_RULES_NO_VARS_MCP: &str = "Act directly without preambles; run independent tool calls in parallel. Call delegate (agent, what, why, task, done, returns) only when another team agent is needed.";
const PROMPT_RULES_NO_VARS_VOKIA_CLI: &str = "Act directly without preambles. To delegate to another team agent, run `vokia-cli delegate --agent <name> --what <what> --why <why> --task <task> --done <done when> --returns <returns>`.";
const MAESTRO_VOKIA_CLI_COMMANDS: &str = "- list_backlog / read_card / create_card / move_card / update_card: read and manage backlog cards (to move to any column: `vokia-cli cmd move_backlog_item --json '{\"projectId\":<id>,\"id\":\"<card>\",\"column\":\"<Backlog|Ready|In progress|In review|Done>\"}'`)
- save_item_plan / artifact_set_criterion: save the plan (short title, short public ID and LLM time estimate, e.g. '~15min') and check off a card's criteria
- submit_for_review: send a finished, validated card to In review and open the final validation
- delegate: delegate to a team leader (--agent --what --why --task --done --returns [--item-id])
- request_decision / propose_request: ask the user for a short, direct decision or propose a card (never paste plans into request_decision)
- memory_graph_query / memory_graph_save: read and save project patterns and useful Vokia commands in the graph to avoid repeated searches
- get_orchestration / list_agents: read the team map and roster (run `vokia-cli tools` only for details you don't know)";
const TOOLS_RULE: &str =
    "Use Vokia tools to read and update the backlog, request user decisions and manage task variables; NEVER invent IDs or paste full plans into request_decision. By default, ANY generated file (PDF, MD, DOCX, CSV, HTML, image, video, audio, etc.) MUST be saved as a project artifact via `artifact` (`op: \"create\"`, `kind: \"arquivo\"`, `title`, `file_path`, or `kind: \"documento\"` for Markdown), unless the user specified a target folder. When finishing, ALWAYS include the clickable artifact link `[Title](artifact:<id>)` in the final message.";
const ADMIN_TOOLS_RULE: &str = "Always prefer the direct MCP tool when one exists (e.g. list_backlog, read_card, create_card, update_card, move_card, delegate, artifact, save_item_plan, artifact_set_criterion, submit_for_review); use app_commands_list (optionally filtered by domain) and app_command_call only as a last resort for admin commands without a direct tool (roles, agents, orchestration, providers, channels or settings). Answer only the current request; don't repeat or re-summarize actions from earlier turns.";
const DELEGATION_TOOL_RULE: &str = "<delegation>Call delegate (agent, what, why, task, done, returns; optional where, when, limits; unlimited parallel in the same turn — queued automatically; keep notify false by default so delegated agents return their results for consolidation, use notify true only for fire-and-forget notices) ONLY when lacking capability, @mentioned, or explicitly requested (mentioning the name is not delegating). When a request involves multiple independent agents, dispatch all delegate calls in parallel in the same turn. NEVER delegate to re-confirm an answer. NEVER paraphrase the user's request: the card already carries it literally. Describe the expected result, not code or line numbers. Use memory_graph_query before broad searches and memory_graph_save for durable facts (cite plans/artifacts by id, never copy them). Stop once done or delegated.</delegation>";
const COORDINATION_RULE: &str = "<coordination>In triagem: follow the triage request (get_orchestration, Fibonacci effort via update_card, plan via save_item_plan); call request_decision only for real product/requirement ambiguity, never per batch/stage. When a stage finishes or reports a blocker (e.g., pending branch/worktree integration), ALWAYS read the plan/card and get_orchestration to check the next stage and who owns it (you or another agent) and delegate/act directly instead of asking the user. Mark completed stages with update_card to check nextStage before delegating or calling submit_for_review.</coordination>";
const PROMPT_RULES_VOKIA_CLI: &str = "Act directly. Variables: `vokia-cli set-variable --name <n> --op <set|append> --value <v>` (`--int`, `--share`) and `get-variables`.";
const TOOLS_RULE_VOKIA_CLI: &str = "Prefer dedicated `vokia-cli` subcommands (`list-backlog`, `read-card`, `create-card`, `update-card`, `move-card`, `delegate`, `artifact`, `save-item-plan`, `set-criterion`, `submit-for-review`, `memory-graph-query`, `memory-graph-save`); use `vokia-cli commands [--domain <dom>]` and `vokia-cli cmd <command> --json <obj>` only as a last resort for admin commands without a subcommand. Answer only the current request; don't repeat earlier turns. By default, ANY generated file (PDF, MD, DOCX, CSV, HTML, image, video, audio, etc.) MUST be saved as a project artifact via `vokia-cli cmd create_artifact --json '{\"projectId\":<id>,\"kind\":\"arquivo\",\"title\":\"...\",\"filePath\":\"...\"}'` (or `\"kind\":\"documento\"` for Markdown), unless the user specified a target folder. When finishing, ALWAYS include `[Title](artifact:<id>)` in the final message. NEVER invent IDs.";
const DELEGATION_TOOL_RULE_VOKIA_CLI: &str = "<delegation>`vokia-cli delegate --agent <a> --what <what> --why <why> --task <task> --done <done when> --returns <returns>` (optional `--where`, `--when`, `--limits`, `--item-id <id>`; unlimited parallel calls in the same turn, queued automatically; keep return enabled by default so results come back for consolidation) ONLY when lacking capability, @mentioned, or explicitly requested (mentioning the name is not delegating). NEVER paraphrase the user's request: the card already carries it literally. Describe the expected result, not code or line numbers. Stop.</delegation>";
const COORDINATION_RULE_VOKIA_CLI: &str = "<coordination>In triagem: follow the triage request (`get_orchestration`, Fibonacci effort via `update_card`, plan via `save_item_plan`); run `vokia-cli request-decision` only for real product/requirement ambiguity, never per batch/stage. When a stage finishes or reports a blocker (e.g., pending branch/worktree integration), ALWAYS read the plan/card and `get_orchestration` to check the next stage and who owns it and delegate/act directly instead of asking the user. Stage done: `update_card`; all done: `vokia-cli cmd submit_for_review --json '{\"itemId\":\"<id>\"}'`.</coordination>";
const STAGE_REPORT_RULE: &str = "On stage completion, mark the criterion via artifact_set_criterion (artifact_id, criterion_id, done true) and update set_variable.";
const STAGE_REPORT_RULE_VOKIA_CLI: &str = "On stage completion, run `vokia-cli set-criterion --artifact-id <id> --criterion-id <c> --done true` and `vokia-cli set-variable`.";
const WEB_SEARCH_HINT_MCP: &str = " To search the web, call `web_search` (query).";
const FIRECRAWL_HINT_VOKIA_CLI: &str = " To read a page as Markdown, run `vokia-cli cmd firecrawl --json '{\"tool\":\"firecrawl_scrape\",\"arguments\":{\"url\":\"...\"}}'`; for project PDF/Word/Excel/PowerPoint files, use firecrawl_parse with {\"filePath\":\"...\"}. Both run inside Vokia; firecrawl_search, map and crawl use the Firecrawl cloud and require user consent.";
const WEB_SEARCH_HINT_VOKIA_CLI: &str = " To search the web, run `vokia-cli cmd web_search --json '{\"query\":\"...\"}'`.";
const INSTRUCTION_FILES_RULE: &str = "The root CLAUDE.md/AGENTS.md in context already applies; don't reread it. When editing a subfolder, read its instruction files up to the root (closest wins). On conflict, reply BLOCKED.";
pub(super) const REJECTION_PREFIX: &str = "Your previous reply was rejected: ";
pub(super) const ALTERNATE_INSTRUCTION: &str = "Your turn. Update the variables toward the goal.";
pub(super) const NO_NAMES: &str = "none";
pub(super) const CHANNEL_NOTE_PREFIX: &str = "Message sent in channel #";
const NO_VARIABLES: &str = "- none";
const GLOBAL_INSTRUCTIONS_LABEL: &str = "User global instructions";
const ROLE_INSTRUCTIONS_LABEL: &str = "Role instructions";
const ROLE_SOURCE_RULE: &str = "Follow only this prompt's instructions (don't look for roles in the repo or invent paths). If a rule is missing, say so and check role_list.";
const LAYER_INSTRUCTIONS_LABEL: &str = "Layer instructions";
const AGENT_INSTRUCTIONS_LABEL: &str = "Agent instructions";
const EXTRA_INSTRUCTIONS_LABEL: &str = "Extra instructions";
const INTERPRETER_INTRO: &str = "You extract a task definition; you don't converse. <leader> is Vokia's top orchestrator: requests reach them and they route each one to the right team. Reply with a JSON object only, no text outside it, with the fields: nova_tarefa (true if the request starts a different subject from the previous one, false if it continues it); objetivo (short sentence); participantes (only who must act: by default the leader, <leader>";
const INTERPRETER_FIELDS: &str = r#", or the agent @mentioned or explicitly told to act (mentioning an agent's name doesn't make it a participant); include both only when the request tells both to act); alternar (true only if the request explicitly asks them to take turns, e.g. alternately or one at a time; otherwise false); variaveis (list of {"nome", "tipo": "numero" | "texto" | "lista", "valor", "regra": "livre" | "mais_um" | "so_leitura"}; use variables when the task has state to track, with or without turns; [] otherwise); parada ({"variavel", "alcanca": a numeric variable name, an integer, or "existe" to stop once the variable has content}, or null); criterio (short sentence on what the conversation shows once the goal is met; if the request says "done when…", use that condition); verificar (true only for a verifiable multi-step goal such as "do X until Y"; otherwise false). Write objetivo, criterio and variable names in the user's language."#;
const EXAMPLES_LABEL: &str = "Examples:";
const TEAMS_LABEL: &str = "Project teams:";
const UNASSIGNED_LABEL: &str = "No team:";
const ROSTER_LABEL: &str = "Roster:";
const NO_LEADER: &str = "none";
const NO_MEMBERS: &str = "none";
const LEADER_TOKEN: &str = "<leader>";
const OTHER_TOKEN: &str = "<other>";
const EXAMPLE_ALTERNATE_COUNT: &str = r#""contem até 20 alternadamente" → {"nova_tarefa":true,"objetivo":"contar até 20 alternadamente","participantes":["<leader>","<other>"],"alternar":true,"variaveis":[{"nome":"contagem","tipo":"numero","valor":0,"regra":"mais_um"},{"nome":"limite","tipo":"numero","valor":20,"regra":"so_leitura"}],"parada":{"variavel":"contagem","alcanca":"limite"}}"#;
const EXAMPLE_ALTERNATE_ANIMAL: &str = r#""fale um animal alternadamente, você e o <other>" → {"nova_tarefa":true,"objetivo":"alternar animais","participantes":["<other>","<leader>"],"alternar":true,"variaveis":[{"nome":"animais","tipo":"lista","valor":[],"regra":"livre"}],"parada":null}"#;
const EXAMPLE_SINGLE: &str = r#""quanto é 1+1?" → {"nova_tarefa":true,"objetivo":"responder 1+1","participantes":["<leader>"],"alternar":false,"variaveis":[],"parada":null}"#;
const EXAMPLE_TARGET_COUNT: &str = r#""conte até 20" sent to <other>, no turn-taking asked → {"nova_tarefa":true,"objetivo":"contar até 20","participantes":["<other>"],"alternar":false,"variaveis":[],"parada":null}"#;
const EXAMPLE_TARGET_REPORT: &str = r#""monte o relatório e me avise quando ele existir" sent to <other> → {"nova_tarefa":true,"objetivo":"montar o relatório","participantes":["<other>"],"alternar":false,"variaveis":[{"nome":"relatorio","tipo":"texto","valor":"","regra":"livre"}],"parada":{"variavel":"relatorio","alcanca":"existe"},"criterio":"o relatório aparece na conversa","verificar":true}"#;

// Exemplos com dois agentes reais (líder e o primeiro outro do elenco); sem outro agente, a alternância não aparece.
pub(super) fn interpreter_role(
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
    registered_role: Option<&Role>,
) -> String {
    let leader = leader_of(orchestration);
    let leader_name = team.name_of(&leader);
    let other = team.profiles().iter().find(|profile| profile.id != leader);
    let other_name = other.map_or(leader_name, |profile| profile.name.as_str());
    let mut examples = Vec::new();
    if other.is_some() {
        examples.extend([EXAMPLE_ALTERNATE_COUNT, EXAMPLE_ALTERNATE_ANIMAL]);
    }
    examples.extend([EXAMPLE_SINGLE, EXAMPLE_TARGET_COUNT, EXAMPLE_TARGET_REPORT]);
    let examples: Vec<String> = examples
        .into_iter()
        .map(|example| {
            example
                .replace(LEADER_TOKEN, leader_name)
                .replace(OTHER_TOKEN, other_name)
        })
        .collect();
    let intro = INTERPRETER_INTRO.replace(LEADER_TOKEN, leader_name);
    let role_section = role_instructions(registered_role);
    format!(
        "{}{} {} {} {}. {role_section}{ROLE_SOURCE_RULE}",
        intro,
        INTERPRETER_FIELDS,
        team_map_text(team, orchestration),
        EXAMPLES_LABEL,
        examples.join(". ")
    )
}

// Sem times cadastrados, o interpretador vê só o elenco (o líder já está na introdução).
fn team_map_text(team: &Team, orchestration: Option<&OrchestrationSnapshot>) -> String {
    let Some(snapshot) = orchestration else {
        return roster_text(team);
    };
    let outlines = team_outlines(snapshot, team, &[]);
    if outlines.teams.is_empty() {
        return roster_text(team);
    }
    let teams: Vec<String> = outlines.teams.iter().map(team_text).collect();
    let mut text = format!("{TEAMS_LABEL} {}.", teams.join("; "));
    if !outlines.unassigned.is_empty() {
        text.push_str(&format!(
            " {UNASSIGNED_LABEL} {}.",
            join_items(&outlines.unassigned)
        ));
    }
    text
}

fn team_text(team: &TeamOutline) -> String {
    let leader = team.leader.as_deref().unwrap_or(NO_LEADER);
    if let Some(instructions) = &team.instructions {
        return format!(
            "{} (leader: {leader}; instructions: {instructions})",
            team.name
        );
    }
    let members: Vec<String> = team
        .members
        .iter()
        .map(|member| format!("{} ({})", member.name, member.layer))
        .collect();
    let members = if members.is_empty() {
        NO_MEMBERS.to_string()
    } else {
        join_items(&members)
    };
    format!("{} (leader: {leader}; agents: {members})", team.name)
}

// Sem times cadastrados a seção não existe e o Ember segue só com a regra de projeto.
fn maestro_teams_text(
    orchestration: Option<&OrchestrationSnapshot>,
    team: &Team,
    paused: &[Agent],
    auto_triage: bool,
) -> Option<String> {
    let outlines = team_outlines(orchestration?, team, paused);
    if outlines.teams.is_empty() {
        return None;
    }
    let lines: Vec<String> = outlines.teams.iter().map(maestro_team_line).collect();
    let team_rule = if auto_triage {
        MAESTRO_TEAM_RULE_AUTO_TRIAGE
    } else {
        MAESTRO_TEAM_RULE_MANUAL_TRIAGE
    };
    Some(format!(
        "{MAESTRO_TEAMS_LABEL}
{}
{team_rule}",
        lines.join(
            "
"
        )
    ))
}

fn maestro_team_line(team: &TeamOutline) -> String {
    let leader = team.leader.as_deref().unwrap_or(NO_AVAILABLE_LEADER);
    let description = match &team.instructions {
        Some(instructions) => format!("Instructions: {instructions}"),
        None => {
            let members: Vec<String> = team
                .members
                .iter()
                .map(|member| {
                    format!(
                        "{} ({}; layer {}, {})",
                        member.name, member.role, member.layer, member.layer_kind
                    )
                })
                .collect();
            let members = if members.is_empty() {
                NO_TEAM_MEMBERS.to_string()
            } else {
                join_items(&members)
            };
            format!("Members: {members}")
        }
    };
    format!(
        "- {} ({}) | leader: {leader} | {description}",
        team.id, team.name
    )
}

fn roster_text(team: &Team) -> String {
    let items: Vec<String> = team
        .profiles()
        .iter()
        .map(|profile| format!("{} ({})", profile.name, profile.role))
        .collect();
    format!("{ROSTER_LABEL} {}.", join_items(&items))
}
pub(super) const GOAL_VERIFIER_ROLE: &str = "You check whether a goal was met. You don't converse or execute anything: judge only from the conversation and the criterion in the message. Reply exactly in this format: line 1, only ATINGIDO, INCOMPLETO or SEM_AVANCO; line 2, Motivo: <up to 200 characters>; only when line 1 is INCOMPLETO, line 3, Proximo: <short instruction, up to 200 characters>. ATINGIDO only when the criterion is observably met in the conversation. INCOMPLETO when something is missing and the task can continue. SEM_AVANCO when the conversation repeats itself without progress. Write Motivo and Proximo in the user's language.";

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
            )
        };
        Self {
            opening: prompt(CONVERSATION_ITEMS, true, instruction),
            follow_up: prompt(NO_CONVERSATION, false, &follow_up_instruction),
            minimal: prompt(RECOVERY_CONVERSATION_ITEMS, true, instruction),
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
        return sections.join("
");
    }
    let rules = match (has_variables, tool_mode) {
        (true, ToolPromptMode::Mcp) => PROMPT_RULES_TOOLS,
        (true, ToolPromptMode::VokiaCli) => PROMPT_RULES_VOKIA_CLI,
        (true, ToolPromptMode::None) => PROMPT_RULES,
        (false, ToolPromptMode::Mcp) => PROMPT_RULES_NO_VARS_MCP,
        (false, ToolPromptMode::VokiaCli) => PROMPT_RULES_NO_VARS_VOKIA_CLI,
        (false, ToolPromptMode::None) => PROMPT_RULES_NO_VARS,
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
pub(super) fn maestro_role(
    base: &str,
    tools: &[Value],
    choices: &ProjectChoices,
    orchestration: Option<&OrchestrationSnapshot>,
    team: &Team,
    paused: &[Agent],
    tool_mode: ToolPromptMode,
    auto_triage: bool,
) -> String {
    let pinned = choices.pinned.as_deref().unwrap_or(NO_PROJECT_TEXT);
    let labels = if choices.labels.is_empty() {
        NO_PROJECT_TEXT.to_string()
    } else {
        join_items(&choices.labels)
    };
    let projects = format!("{MAESTRO_PINNED_LABEL} {pinned}. {MAESTRO_PROJECTS_LABEL} {labels}.");
    let teams = maestro_teams_text(orchestration, team, paused, auto_triage)
        .map(|text| format!(" {text}"))
        .unwrap_or_default();
    let cli_hint = match tool_mode {
        ToolPromptMode::Mcp => MAESTRO_APP_COMMANDS_MCP,
        ToolPromptMode::VokiaCli => MAESTRO_APP_COMMANDS_VOKIA_CLI,
        ToolPromptMode::None => "",
    };
    let instructions = if auto_triage {
        MAESTRO_INSTRUCTIONS_AUTO_TRIAGE
    } else {
        MAESTRO_INSTRUCTIONS_MANUAL_TRIAGE
    };
    let head =
        format!("{base} {instructions} {MAESTRO_PROJECT_RULE} {projects}{teams}{cli_hint}");
    // O servidor MCP já entrega o schema das ferramentas; no CLI vai só o catálogo compacto das essenciais.
    match tool_mode {
        ToolPromptMode::Mcp => return head,
        ToolPromptMode::VokiaCli => {
            return format!("{head} {MAESTRO_COMMANDS_LABEL}\n{MAESTRO_VOKIA_CLI_COMMANDS}");
        }
        ToolPromptMode::None => {}
    }
    let commands: Vec<String> = tools.iter().filter_map(command_line).collect();
    if commands.is_empty() {
        return head;
    }
    format!("{head} {MAESTRO_COMMANDS_LABEL}\n{}", commands.join("\n"))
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
) -> &'static str {
    if has_native_web_search || !web_search_configured {
        return "";
    }
    match tool_mode {
        ToolPromptMode::Mcp => WEB_SEARCH_HINT_MCP,
        ToolPromptMode::VokiaCli => WEB_SEARCH_HINT_VOKIA_CLI,
        ToolPromptMode::None => "",
    }
}

// No MCP a ferramenta `firecrawl` já se descreve em tools/list; só a CLI precisa do lembrete.
pub(super) fn firecrawl_prompt_hint(tool_mode: ToolPromptMode) -> &'static str {
    match tool_mode {
        ToolPromptMode::VokiaCli => FIRECRAWL_HINT_VOKIA_CLI,
        _ => "",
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
    );
    let hint = web_search_prompt_hint(tool_mode, has_native_web_search, web_search_configured);
    if hint.is_empty() {
        base
    } else {
        format!("{base}{hint}")
    }
}

pub(super) fn role(
    profile: &AgentProfile,
    registered_role: Option<&Role>,
    roster: &str,
    layer: Option<&LayerContext>,
    project_context: &str,
    tool_mode: ToolPromptMode,
    scope: ToolScope,
    global_instructions: Option<&str>,
) -> String {
    // Sem o servidor MCP/Vokia CLI a sessão volta a ensinar os marcadores de texto.
    let tools_rules = match tool_mode {
        // Quem executa uma etapa não monta plano nem coordena: essas regras só pesam no prompt de quem distribui trabalho.
        ToolPromptMode::Mcp => match scope {
            ToolScope::Coordinator => format!(
                "{DELEGATION_TOOL_RULE} {COORDINATION_RULE} {STAGE_REPORT_RULE} {PLAN_PROTOCOL_HINT} {TOOLS_RULE} {ADMIN_TOOLS_RULE} {ROLE_SOURCE_RULE}"
            ),
            ToolScope::Worker => format!("{DELEGATION_TOOL_RULE} {STAGE_REPORT_RULE} {TOOLS_RULE} {ROLE_SOURCE_RULE}"),
        },
        ToolPromptMode::VokiaCli => match scope {
            ToolScope::Coordinator => format!(
                "{DELEGATION_TOOL_RULE_VOKIA_CLI} {COORDINATION_RULE_VOKIA_CLI} {STAGE_REPORT_RULE_VOKIA_CLI} {PLAN_PROTOCOL_HINT} {TOOLS_RULE_VOKIA_CLI} {ROLE_SOURCE_RULE}"
            ),
            ToolScope::Worker => format!(
                "{DELEGATION_TOOL_RULE_VOKIA_CLI} {STAGE_REPORT_RULE_VOKIA_CLI} {TOOLS_RULE_VOKIA_CLI} {ROLE_SOURCE_RULE}"
            ),
        },
        ToolPromptMode::None => format!("{DELEGATION_RULE} {DECISION_RULE} {CARD_RULE} {ROLE_SOURCE_RULE}"),
    };
    let global_section = global_instructions_section(global_instructions);
    let role_section = role_instructions(registered_role);
    let layer_sections = layer_sections(layer);
    let extra = extra_instructions(profile);
    format!(
        "<role>You are {}, {}.</role>\n{GROUNDING_RULE}\n{global_section}{role_section}{roster} {tools_rules} {layer_sections}{extra}{PROJECT_RULE} {INSTRUCTION_FILES_RULE} {project_context}",
        profile.name, profile.role
    )
}

// Sem arquivo global (ou vazio), o prompt sai igual ao de antes.
fn global_instructions_section(text: Option<&str>) -> String {
    match text.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => format!("{GLOBAL_INSTRUCTIONS_LABEL}: {text} "),
        None => String::new(),
    }
}

// Papel sem descrição nem instruções não gera seção.
fn role_instructions(role: Option<&Role>) -> String {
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
    format!("{ROLE_INSTRUCTIONS_LABEL} {}: {} ", role.name, texts.join(" "))
}

// Sem instruções extras, o prompt sai igual ao de antes.
fn extra_instructions(profile: &AgentProfile) -> String {
    if profile.extra_instructions.is_empty() {
        return String::new();
    }
    format!(
        " {EXTRA_INSTRUCTIONS_LABEL}: {}",
        profile.extra_instructions
    )
}

// Cada seção só existe com texto; sem nenhuma, o resultado é vazio e o prompt segue igual ao de antes.
fn layer_sections(layer: Option<&LayerContext>) -> String {
    let Some(layer) = layer else {
        return String::new();
    };
    let mut sections = Vec::new();
    if !layer.layer_instructions.is_empty() {
        sections.push(format!(
            "{LAYER_INSTRUCTIONS_LABEL} {}: {}",
            layer.layer_name, layer.layer_instructions
        ));
    }
    if !layer.agent_instructions.is_empty() {
        sections.push(format!(
            "{AGENT_INSTRUCTIONS_LABEL}: {}",
            layer.agent_instructions
        ));
    }
    if !layer.agent_criteria.is_empty() {
        sections.push(format!("{CRITERIA_LABEL} {}", layer.agent_criteria));
    }
    if let Some(rules) = &layer.map_rules {
        sections.push(rules.clone());
    }
    sections
        .iter()
        .map(|section| format!("{section} "))
        .collect()
}

pub(super) fn channel_note(name: &str, member_names: &[String], outside_agents: &[String]) -> String {
    let outside = if outside_agents.is_empty() {
        String::new()
    } else {
        format!(" Outside the channel: {}.", outside_agents.join(", "))
    };
    format!(
        "{CHANNEL_NOTE_PREFIX}{name} (members: {}).{outside} Shared Discord-style channel: join the discussion within your scope; if the topic is entirely outside your context, briefly say it doesn't apply; to bring in an agent from outside the channel, include `#convidar-canal <id>` in your reply.",
        member_names.join(", ")
    )
}

#[cfg(test)]
#[path = "prompts_tests.rs"]
mod tests;
