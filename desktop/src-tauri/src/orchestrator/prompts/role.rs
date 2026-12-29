use super::super::project_context::project_rule;
use super::tool_hints::{web_search_prompt_hint, ToolPromptMode};
use crate::agents::AgentProfile;
use crate::i18n::format;
use crate::i18n::Locale;
use crate::i18n::TextKey;
use crate::mcp::ToolScope;
use crate::mcp::MAX_DELEGATIONS_PER_REPLY;
use crate::orchestration::snapshot::LayerContext;
use crate::plan_proposal::plan_protocol_hint;
use crate::roles::Role;

pub(super) const ROLE_SOURCE_RULE: TextKey = TextKey("prompts.roleSourceRule");

pub(super) const DELIVERABLE_LOCATION_RULE: TextKey = TextKey("prompts.deliverableLocationRule");

pub(super) const PUBLIC_NAMES_RULE: TextKey = TextKey("prompts.publicNamesRule");

pub(super) const PROTOTYPE_COMMANDS_RULE: TextKey = TextKey("prompts.prototypeCommandsRule");

pub(super) const EXTRA_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.extraInstructionsLabel");

pub(super) const AGENT_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.agentInstructionsLabel");

pub(super) const LAYER_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.layerInstructionsLabel");

pub(super) const ROLE_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.roleInstructionsLabel");

pub(super) const GLOBAL_INSTRUCTIONS_LABEL: TextKey = TextKey("prompts.globalInstructionsLabel");

pub(super) const CHANNEL_NOTE_PREFIX: TextKey = TextKey("prompts.channelNotePrefix");

pub(super) const INSTRUCTION_FILES_RULE: TextKey = TextKey("prompts.instructionFilesRule");

pub(super) const STAGE_REPORT_RULE_VOKIA_CLI: TextKey = TextKey("prompts.stageReportRuleVokiaCli");

pub(super) const STAGE_REPORT_RULE: TextKey = TextKey("prompts.stageReportRule");

pub(super) const COORDINATION_RULE_VOKIA_CLI: TextKey = TextKey("prompts.coordinationRuleVokiaCli");

pub(super) const DELEGATION_TOOL_RULE_VOKIA_CLI: &str = "prompts.delegationToolRuleVokiaCli";

pub(super) const TOOLS_RULE_VOKIA_CLI: TextKey = TextKey("prompts.toolsRuleVokiaCli");

pub(super) const COORDINATION_RULE: TextKey = TextKey("prompts.coordinationRule");

pub(super) const DELEGATION_TOOL_RULE: &str = "prompts.delegationToolRule";

pub(super) const ADMIN_TOOLS_RULE: TextKey = TextKey("prompts.adminToolsRule");

pub(super) const TOOLS_RULE: TextKey = TextKey("prompts.toolsRule");

pub(super) const DECISION_RULE: TextKey = TextKey("prompts.decisionRule");

pub(super) const DECISION_FALLBACK_RULE: TextKey = TextKey("prompts.decisionFallbackRule");

pub(super) const CLEAR_QUESTION_RULE: TextKey = TextKey("prompts.clearQuestionRule");

pub(super) const CARD_RULE: TextKey = TextKey("prompts.cardRule");

pub(super) const DELEGATION_RULE: TextKey = TextKey("prompts.delegationRule");

pub(super) const GROUNDING_RULE: TextKey = TextKey("prompts.groundingRule");

pub(super) const CRITERIA_LABEL: TextKey = TextKey("prompts.criteriaLabel");

#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn role_with_options(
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
pub(in crate::orchestrator) fn role(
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
    let clear_question = CLEAR_QUESTION_RULE.get(locale);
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
                "{} {} {} {plan_hint} {} {} {} {} {role_source}",
                delegation_rule(DELEGATION_TOOL_RULE),
                COORDINATION_RULE.get(locale),
                STAGE_REPORT_RULE.get(locale),
                TOOLS_RULE.get(locale),
                DECISION_FALLBACK_RULE.get(locale),
                ADMIN_TOOLS_RULE.get(locale),
                PROTOTYPE_COMMANDS_RULE.get(locale),
            ),
            ToolScope::Worker => format!(
                "{} {} {} {} {} {role_source}",
                delegation_rule(DELEGATION_TOOL_RULE),
                STAGE_REPORT_RULE.get(locale),
                TOOLS_RULE.get(locale),
                DECISION_FALLBACK_RULE.get(locale),
                PROTOTYPE_COMMANDS_RULE.get(locale),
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
        "{identity}\n{}\n{global_section}{role_section}{roster} {tools_rules} {clear_question} {layer_sections}{extra}{} {} {} {} {project_context}",
        GROUNDING_RULE.get(locale),
        project_rule(locale),
        DELIVERABLE_LOCATION_RULE.get(locale),
        PUBLIC_NAMES_RULE.get(locale),
        INSTRUCTION_FILES_RULE.get(locale),
    )
}

// Sem arquivo global (ou vazio), o prompt sai igual ao de antes.
pub(super) fn global_instructions_section(text: Option<&str>, locale: Locale) -> String {
    match text.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => format!("{}: {text} ", GLOBAL_INSTRUCTIONS_LABEL.get(locale)),
        None => String::new(),
    }
}

// Papel sem descrição nem instruções não gera seção.
pub(super) fn role_instructions(role: Option<&Role>, locale: Locale) -> String {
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
pub(super) fn extra_instructions(profile: &AgentProfile, locale: Locale) -> String {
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
pub(super) fn layer_sections(layer: Option<&LayerContext>, locale: Locale) -> String {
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

pub(in crate::orchestrator) fn channel_note(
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

pub(in crate::orchestrator) fn general_channel_note(locale: Locale) -> String {
    format!("{}geral.", CHANNEL_NOTE_PREFIX.get(locale))
}
