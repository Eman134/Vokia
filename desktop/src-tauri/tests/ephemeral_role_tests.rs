use super::RoomRole;
use crate::i18n::Locale;
use crate::orchestrator::prompts::ToolPromptMode;

fn base_role(tool_mode: ToolPromptMode, locale: Locale) -> RoomRole<'static> {
    RoomRole {
        locale,
        room_instructions: "",
        agent_instructions: "",
        flow_context: Some("Agente ativo nesta thread: Ember (id: ember)"),
        project_context: None,
        global_instructions: None,
        roster_summary: Some("- Scout (id: scout): Pesquisador\n- Lumen (id: lumen): Desenvolvedor Frontend"),
        planning_note: None,
        is_orchestrator: true,
        tool_mode,
        has_shell: false,
    }
}

#[test]
fn mcp_mode_teaches_delegate_tool_instead_of_text_marker() {
    let rendered = base_role(ToolPromptMode::Mcp, Locale::PtBr).render();
    assert!(
        rendered.contains("chame a ferramenta `delegate`"),
        "MCP mode must instruct calling delegate tool: {rendered}"
    );
    assert!(
        rendered.contains("senão a delegação não acontece"),
        "MCP mode must warn against prose-only delegation: {rendered}"
    );
    assert!(
        !rendered.contains("@<Name>: <request>"),
        "MCP mode must not teach text-only @<Name>: <request>: {rendered}"
    );
    assert!(
        rendered.contains("Se request_decision não aparecer"),
        "MCP mode should use decision fallback rule: {rendered}"
    );
    assert!(
        rendered.contains("acao_manual") && rendered.contains("próxima ação"),
        "MCP mode must reinforce request_decision for manual human action and next-action suggestions: {rendered}"
    );
}

#[test]
fn vokia_cli_mode_teaches_cli_delegate_command() {
    let rendered = base_role(ToolPromptMode::VokiaCli, Locale::EnUs).render();
    assert!(
        rendered.contains("run `vokia-cli delegate"),
        "VokiaCli mode must instruct running vokia-cli delegate: {rendered}"
    );
    assert!(
        rendered.contains("vokia-cli request-decision") && rendered.contains("suggested next actions"),
        "VokiaCli mode must reinforce request-decision for manual actions and next actions: {rendered}"
    );
    assert!(
        !rendered.contains("@<Name>: <request>"),
        "VokiaCli mode must not teach text-only @<Name>: <request>: {rendered}"
    );
}

#[test]
fn text_only_mode_teaches_text_delegation_and_decision_markers() {
    let rendered = base_role(ToolPromptMode::None, Locale::PtBr).render();
    assert!(
        rendered.contains("@<Name>: <request>"),
        "TextOnly mode must teach @<Name>: <request>: {rendered}"
    );
    assert!(
        rendered.contains("#decisao") && rendered.contains("ação humana") && rendered.contains("próximas ações"),
        "TextOnly mode must teach #decisao marker for human actions and next actions: {rendered}"
    );
    assert!(
        !rendered.contains("chame a ferramenta `delegate`"),
        "TextOnly mode must not mention MCP delegate tool: {rendered}"
    );
}
