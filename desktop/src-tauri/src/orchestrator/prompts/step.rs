use super::super::turns::NO_CONVERSATION;
use super::tool_hints::ToolPromptMode;
use crate::agents::Agent;
use crate::i18n::Locale;
use crate::i18n::TextKey;
use crate::task::Cache;
use crate::task::Rule;
use crate::task::Scope;
use crate::task::TaskDefinition;
use crate::task::Variable;
use crate::task::CONVERSATION_ITEMS;
use crate::task::CONVERSATION_VAR;
use crate::task::RECOVERY_CONVERSATION_ITEMS;

pub(super) const NO_VARIABLES: &str = "- none";

pub(super) const PROMPT_RULES_VOKIA_CLI: TextKey = TextKey("prompts.promptRulesVokiaCli");

pub(super) const PROMPT_RULES_NO_VARS_VOKIA_CLI: TextKey =
    TextKey("prompts.promptRulesNoVarsVokiaCli");

pub(super) const PROMPT_RULES_NO_VARS_MCP: TextKey = TextKey("prompts.promptRulesNoVarsMcp");

pub(super) const PROMPT_RULES_NO_VARS: TextKey = TextKey("prompts.promptRulesNoVars");

pub(super) const PROMPT_RULES_TOOLS: TextKey = TextKey("prompts.promptRulesTools");

pub(super) const PROMPT_RULES: TextKey = TextKey("prompts.promptRules");

pub(in crate::orchestrator) struct StepPrompts {
    pub(in crate::orchestrator) opening: String,
    pub(in crate::orchestrator) follow_up: String,
    pub(in crate::orchestrator) minimal: String,
}

impl StepPrompts {
    pub(in crate::orchestrator) fn build(
        cache: &Cache,
        definition: &TaskDefinition,
        agent: &Agent,
        instruction: &str,
        tool_mode: ToolPromptMode,
        card: Option<&str>,
        locale: Locale,
    ) -> Self {
        let follow_up_instruction =
            super::super::delegation_brief::strip_resume_redundant_sections(instruction);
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

    // O follow-up não reenvia o card (a instância guarda uma conversa por card, mas a retomada de outro card ou após
    // reiniciar ainda pode trazer o anterior): o ponteiro fixa o card atual e manda reler o estado dele.
    pub(in crate::orchestrator) fn with_current_card(self, pointer: Option<&str>) -> Self {
        let Some(pointer) = pointer else {
            return self;
        };
        Self {
            follow_up: format!("{pointer}\n{}", self.follow_up),
            ..self
        }
    }

    // O modo do projeto muda entre turnos da mesma sessão: a nota completa vai na abertura/recuperação
    // e uma versão curta no follow-up para não reenviar centenas de caracteres a cada turno.
    pub(in crate::orchestrator) fn with_mode_notes(
        self,
        opening_note: Option<&str>,
        follow_up_note: Option<&str>,
    ) -> Self {
        let append = |prompt: String, note: Option<&str>| match note {
            Some(note) => format!("{prompt}\n\n{note}"),
            None => prompt,
        };
        Self {
            opening: append(self.opening, opening_note),
            follow_up: append(self.follow_up, follow_up_note.or(opening_note)),
            minimal: append(self.minimal, opening_note),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn step_prompt(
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
    // Em follow-up (sessão já aberta), o objetivo já foi enviado na abertura.
    if !plain_request && with_request {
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
        sections.push(format!("variables:\n{}", variables_listing(cache, agent)));
    }
    let conversation = cache.recent_conversation(conversation_items);
    if !conversation.is_empty() {
        let entries: Vec<String> = conversation
            .into_iter()
            .map(|entry| format!("- {entry}"))
            .collect();
        sections.push(format!("conversation:\n{}", entries.join("\n")));
    }
    let label = if plain_request {
        "request"
    } else {
        "instruction"
    };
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

pub(super) fn describe_variable(variable: &Variable) -> String {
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

pub(super) fn scope_label(scope: Scope) -> &'static str {
    match scope {
        Scope::Private => "priv",
        Scope::Team => "shared",
    }
}
