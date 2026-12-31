use crate::i18n::{self, Locale};
use crate::mcp::MAX_DELEGATIONS_PER_REPLY;

use super::prompts::{shell_prompt_hint, ToolPromptMode};

// Papel de um agente na thread avulsa: ferramentas, colegas, projeto e instruções, nesta ordem.
pub(super) struct RoomRole<'a> {
    pub(super) locale: Locale,
    pub(super) room_instructions: &'a str,
    pub(super) agent_instructions: &'a str,
    pub(super) flow_context: Option<&'a str>,
    pub(super) project_context: Option<&'a str>,
    pub(super) global_instructions: Option<&'a str>,
    pub(super) roster_summary: Option<&'a str>,
    pub(super) planning_note: Option<&'a str>,
    pub(super) is_orchestrator: bool,
    pub(super) tool_mode: ToolPromptMode,
    pub(super) has_shell: bool,
}

impl RoomRole<'_> {
    pub(super) fn render(&self) -> String {
        let mut parts = Vec::new();
        self.push_section(&mut parts, "ephemeral.threadContext", self.flow_context.unwrap_or_default());
        self.push_tools(&mut parts);
        parts.extend(self.planning_note.map(str::to_string));
        self.push_roster(&mut parts);
        parts.extend(self.project_context.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string));
        self.push_section(&mut parts, "ephemeral.globalInstructions", self.global_instructions.unwrap_or_default());
        self.push_section(&mut parts, "ephemeral.roomInstructions", self.room_instructions);
        self.push_section(&mut parts, "ephemeral.agentInstructions", self.agent_instructions);
        parts.join("\n\n")
    }

    fn text(&self, key: &str) -> &'static str {
        i18n::text(self.locale, key)
    }

    fn push_section(&self, parts: &mut Vec<String>, title: &str, body: &str) {
        let body = body.trim();
        if !body.is_empty() {
            parts.push(format!("{}\n{body}", self.text(title)));
        }
    }

    fn push_tools(&self, parts: &mut Vec<String>) {
        parts.push(self.text("prompts.clearQuestionRule").to_string());
        let (tools_rule, decision_rule) = match self.tool_mode {
            ToolPromptMode::Mcp => ("prompts.toolsRule", "ephemeral.decisionToolRule"),
            ToolPromptMode::VokiaCli => ("prompts.toolsRuleVokiaCli", "ephemeral.decisionToolRuleVokiaCli"),
            ToolPromptMode::None => {
                parts.push(self.text("prompts.decisionRule").to_string());
                return;
            }
        };
        parts.push(self.text(tools_rule).to_string());
        parts.push(self.text(decision_rule).to_string());
        parts.push(self.text("prompts.decisionFallbackRule").to_string());
        let shell_hint = shell_prompt_hint(self.tool_mode, self.has_shell, self.locale);
        if !shell_hint.trim().is_empty() {
            parts.push(shell_hint.trim().to_string());
        }
    }

    fn push_roster(&self, parts: &mut Vec<String>) {
        let Some(roster) = self.roster_summary else {
            return;
        };
        let max = MAX_DELEGATIONS_PER_REPLY.to_string();
        let delegation_rule = match self.tool_mode {
            ToolPromptMode::Mcp => i18n::format(self.locale, "ephemeral.delegationToolRule", &[("max", &max)]),
            ToolPromptMode::VokiaCli => {
                i18n::format(self.locale, "ephemeral.delegationToolRuleVokiaCli", &[("max", &max)])
            }
            ToolPromptMode::None => self.text("prompts.delegationRule").to_string(),
        };
        parts.push(format!(
            "{delegation_rule}\n\n{}\n{roster}",
            self.text("ephemeral.availableAgents"),
        ));
        if self.is_orchestrator && self.tool_mode != ToolPromptMode::None {
            parts.push(self.text("prompts.broadcastRule").to_string());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/ephemeral_role_tests.rs"]
mod tests;
