use std::collections::HashMap;

use serde_json::json;

use crate::claude::{ToolCategory, ToolStatus, TurnActivity};
use crate::orchestrator::work_steps::WorkStepCollector;

use super::tool_updates::apply_tool_call_update;
use super::usage::extract_usage_from_result;

#[test]
fn agy_acp_tool_call_e_update_preenchem_tools_target_e_step_label() {
    let mut activity = TurnActivity::default();
    let mut tool_index = HashMap::new();
    let mut work_steps = WorkStepCollector::new();

    let start = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "call_1",
        "name": "read_file",
        "args": { "Path": "C:\\repo\\desktop\\package.json", "StartLine": 1, "EndLine": 1 },
        "status": "in_progress",
        "kind": "read",
        "title": "File desktop/package.json"
    });
    apply_tool_call_update(&start, &mut activity, &mut tool_index, &mut work_steps);

    assert_eq!(activity.tools.len(), 1);
    assert_eq!(activity.tools[0].name, "read_file");
    assert_eq!(activity.tools[0].category, ToolCategory::Read);
    assert_eq!(activity.tools[0].target, "C:\\repo\\desktop\\package.json");
    assert_eq!(activity.tools[0].status, ToolStatus::Running);
    assert_eq!(
        activity.current_step_label.as_deref(),
        Some("Lendo package.json")
    );

    let finish = json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "call_1",
        "name": "run_command",
        "args": { "CommandLine": "cargo test" },
        "status": "completed",
        "kind": "execute",
        "rawOutput": "ok"
    });
    apply_tool_call_update(&finish, &mut activity, &mut tool_index, &mut work_steps);
    assert_eq!(activity.tools.len(), 1);
    assert_eq!(activity.tools[0].status, ToolStatus::Ok);
    assert_eq!(activity.tools[0].result.as_deref(), Some("ok"));
}

#[test]
fn agy_call_mcp_tool_vira_a_ferramenta_real_com_os_argumentos_nas_etapas() {
    let mut activity = TurnActivity::default();
    let mut tool_index = HashMap::new();
    let mut work_steps = WorkStepCollector::new();

    let call = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "call_mcp",
        "name": "call_mcp_tool",
        "args": {
            "ServerName": "vokia",
            "ToolName": "post_channel_message",
            "Arguments": "{\"channel\":\"geral\",\"text\":\"Oi, pessoal\"}"
        },
        "status": "completed",
        "kind": "execute",
        "rawOutput": "Mensagem gravada no canal geral."
    });
    apply_tool_call_update(&call, &mut activity, &mut tool_index, &mut work_steps);

    let tool = &activity.tools[0];
    assert_eq!(tool.name, "mcp__vokia__post_channel_message");
    assert_eq!(tool.category, ToolCategory::App);
    assert_eq!(tool.args.as_deref(), Some("channel=geral text=Oi, pessoal"));
    let block = work_steps
        .format(crate::i18n::Locale::PtBr)
        .expect("etapas")
        .block;
    assert!(
        block.contains(
            "tool mcp__vokia__post_channel_message :: channel=geral text=Oi, pessoal (ok)"
        ),
        "{block}"
    );
}

#[test]
fn extract_usage_from_result_estima_custo_para_gemini_4_hydrogen_com_cached_read_tokens() {
    let payload = json!({
        "stopReason": "end_turn",
        "usage": {
            "inputTokens": 12760,
            "outputTokens": 238,
            "cachedReadTokens": 8393,
            "cachedWriteTokens": 0,
            "thoughtTokens": 145
        }
    });
    let usage = extract_usage_from_result(&payload, None, "gemini-4-hydrogen-medium")
        .expect("usage deve ser extraído");
    assert_eq!(usage.input_tokens, Some(12760));
    assert_eq!(usage.output_tokens, Some(238));
    assert_eq!(usage.cached_input_tokens, Some(8393));
    assert_eq!(usage.cache_write_tokens, Some(0));
    assert_eq!(usage.thought_tokens, Some(145));
    assert!(
        usage.cost_usd.is_some_and(|c| c > 0.0),
        "cost_usd={:?}",
        usage.cost_usd
    );
}

#[test]
fn aviso_de_cota_entregue_como_texto_do_agente_conta_como_limite() {
    use crate::claude::is_limit_notice_reply;

    let patterns = vec!["quota".to_string(), "429".to_string()];
    let notice = "⚠ Individual quota reached. Please upgrade your subscription to increase your limits.";
    assert!(is_limit_notice_reply(notice, &patterns));
    assert!(is_limit_notice_reply(notice, &[]));
    assert!(!is_limit_notice_reply("", &patterns));
    assert!(!is_limit_notice_reply("Triagem concluída, plano salvo.", &patterns));
    let long_answer = format!("Explicação sobre quota de API. {}", "detalhe ".repeat(100));
    assert!(!is_limit_notice_reply(&long_answer, &patterns));
}
