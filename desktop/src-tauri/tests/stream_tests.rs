use super::*;

const SYSTEM_LINE: &str = r#"{"type":"system","subtype":"init","session_id":"sess-1"}"#;
const RESULT_LINE: &str = r#"{"type":"result","subtype":"success","is_error":false,"result":"ok","session_id":"sess-1"}"#;
const RATE_LIMIT_LINE: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.33,"resetsAt":1793083800,"status":"allowed"},"seven_day":{"utilization":0.52,"resetsAt":1793426400,"status":"allowed"}}},"uuid":"u-1","session_id":"sess-1"}"#;
const RATE_LIMIT_LATER_LINE: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.91,"resetsAt":1793083800,"status":"allowed"},"seven_day":{"utilization":0.55,"resetsAt":1793426400,"status":"allowed"}}},"uuid":"u-2","session_id":"sess-1"}"#;
const RATE_LIMIT_EXPIRED_LINE: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.91,"resetsAt":1700000000,"status":"allowed"},"seven_day":{"utilization":0.55,"resetsAt":1793426400,"status":"allowed"}}},"uuid":"u-3","session_id":"sess-1"}"#;
const RATE_LIMIT_MALFORMED_LINE: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":"alto","resetsAt":1793083800},"seven_day":{"utilization":0.52,"resetsAt":1793426400}}}}"#;
const RATE_LIMIT_TRUNCATED_LINE: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":0.33"#;
const NOT_JSON_LINE: &str = "isto não é json";

fn stream(lines: &[&str]) -> Vec<u8> {
    lines.join("\n").into_bytes()
}

#[test]
fn linha_de_limite_valida_vira_janelas_de_uso_e_reset() {
    let stdout = stream(&[SYSTEM_LINE, RATE_LIMIT_LINE, RESULT_LINE]);

    let (response, limits) = parse_stream(&stdout).unwrap();
    let limits = limits.expect("a linha rate_limit_event deveria virar limites");

    assert_eq!(response.result, "ok");
    assert_eq!(limits.five_hour.utilization, 0.33);
    assert_eq!(limits.five_hour.resets_at, 1793083800);
    assert_eq!(limits.seven_day.utilization, 0.52);
    assert_eq!(limits.seven_day.resets_at, 1793426400);
}

#[test]
fn ultima_linha_de_limite_valida_prevalece() {
    let stdout = stream(&[RATE_LIMIT_LINE, RATE_LIMIT_LATER_LINE, RESULT_LINE]);

    let (_, limits) = parse_stream(&stdout).unwrap();

    assert_eq!(limits.unwrap().five_hour.utilization, 0.91);
}

#[test]
fn linha_de_limite_malformada_mantem_o_ultimo_valor_valido() {
    let stdout = stream(&[RATE_LIMIT_LINE, RATE_LIMIT_MALFORMED_LINE, RESULT_LINE]);

    let (response, limits) = parse_stream(&stdout).unwrap();

    assert_eq!(response.result, "ok");
    assert_eq!(limits.unwrap().five_hour.utilization, 0.33);
}

#[test]
fn linha_de_limite_malformada_sem_valor_anterior_devolve_sem_limites() {
    let stdout = stream(&[RATE_LIMIT_MALFORMED_LINE, RESULT_LINE]);

    let (response, limits) = parse_stream(&stdout).unwrap();

    assert_eq!(response.result, "ok");
    assert!(limits.is_none());
}

#[test]
fn linha_de_limite_truncada_falha_como_json_invalido() {
    let stdout = stream(&[RATE_LIMIT_TRUNCATED_LINE, RESULT_LINE]);

    assert!(matches!(
        parse_stream(&stdout),
        Err(ClaudeError::InvalidJson(_))
    ));
}

#[test]
fn linha_que_nao_e_json_continua_falhando_como_antes() {
    let stdout = stream(&[NOT_JSON_LINE, RESULT_LINE]);

    assert!(matches!(
        parse_stream(&stdout),
        Err(ClaudeError::InvalidJson(_))
    ));
}

#[test]
fn sem_linha_de_limite_devolve_resposta_sem_limites() {
    let stdout = stream(&[SYSTEM_LINE, RESULT_LINE]);

    let (response, limits) = parse_stream(&stdout).unwrap();

    assert_eq!(response.result, "ok");
    assert!(limits.is_none());
}

#[test]
fn reset_ja_passado_chega_sem_alteracao() {
    // A expiração é decidida no front (useUsage.visible); o parser só repassa o dado.
    let stdout = stream(&[RATE_LIMIT_EXPIRED_LINE, RESULT_LINE]);

    let (_, limits) = parse_stream(&stdout).unwrap();

    assert_eq!(limits.unwrap().five_hour.resets_at, 1700000000);
}

#[test]
fn quebras_de_linha_crlf_nao_quebram_a_leitura() {
    let stdout = format!("{RATE_LIMIT_LINE}\r\n{RESULT_LINE}\r\n").into_bytes();

    let (response, limits) = parse_stream(&stdout).unwrap();

    assert_eq!(response.result, "ok");
    assert_eq!(limits.unwrap().seven_day.utilization, 0.52);
}

#[test]
fn stream_sem_linha_result_falha_com_missing_result() {
    let stdout = stream(&[RATE_LIMIT_LINE]);

    assert!(matches!(
        parse_stream(&stdout),
        Err(ClaudeError::MissingResult)
    ));
}

const REAL_RATE_LIMIT_LINE: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1795240800,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"five_hour":{"utilization":0,"resetsAt":1795225200,"status":"allowed"},"seven_day":{"utilization":1,"resetsAt":1795240800,"status":"rejected","surpassedThreshold":1}}},"uuid":"fbaa6668-b4e5-42f1-b4d0-8b931036682e","session_id":"00e7c1b9-3a1b-4a7e-80b1-a65d975f3d43"}"#;
const REAL_ASSISTANT_LINE: &str = r#"{"type":"assistant","message":{"diagnostics":null,"id":"12d3bbbb-ba17-4abc-8af7-a8e0e21fd69e","container":null,"model":"<synthetic>","role":"assistant","stop_details":null,"stop_reason":"stop_sequence","stop_sequence":"","type":"message","usage":{"output_tokens_details":null,"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0},"content":[{"type":"text","text":"You've hit your weekly limit · resets 3am (America/Sao_Paulo)"}]},"error":"rate_limit","is_api_error_message":true,"api_error_status":429,"api_error":"usage_limit_reached"}"#;
const REAL_RESULT_LINE: &str = r#"{"duration_api_ms":0,"stop_reason":"stop_sequence","session_id":"00e7c1b9-3a1b-4a7e-80b1-a65d975f3d43","total_cost_usd":0,"is_error":true,"num_turns":1,"subtype":"success","api_error_status":429,"api_error_type":"rate_limit_error","api_error_origin":"first_party","api_error":"usage_limit_reached","result":"You've hit your weekly limit · resets 3am (America/Sao_Paulo)","type":"result"}"#;

#[test]
fn saida_real_da_cli_claude_com_limite_semanal_esgotado_vira_usage_limit_com_resets_at_e_is_limit() {
    let stdout = stream(&[SYSTEM_LINE, REAL_RATE_LIMIT_LINE, REAL_ASSISTANT_LINE, REAL_RESULT_LINE]);
    let (response, limits) = parse_stream(&stdout).expect("parse_stream deve processar a saida real");
    let Err(err) = into_reply(response, limits) else {
        panic!("deveria retornar erro de limite de uso");
    };

    assert!(err.is_limit(), "err.is_limit() deve ser true");
    assert_eq!(err.to_string(), "Limite esgotado");

    let usage_limit = err.usage_limit().expect("deve extrair UsageLimit estruturado");
    assert_eq!(usage_limit.window, LimitName::SevenDay);
    assert_eq!(usage_limit.resets_at, 1795240800);
}

#[test]
fn live_session_com_cli_real_claude_retorna_usage_limit() {
    let Ok(claude_path) = which::which("claude") else {
        return;
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime tokio");
    rt.block_on(async {
        let mut session = crate::claude::LiveSession::open(
            &claude_path,
            &[],
            "",
            "haiku",
            crate::claude::Access::TextOnly,
            None,
            None,
        )
        .expect("LiveSession deve abrir com a CLI real");

        let res = session
            .send(
                "Responda OK",
                |_| async { crate::claude::PermissionVerdict::Deny(None) },
                |_| {},
                |_| {},
            )
            .await;

        let Err(err) = res else {
            panic!("deveria falhar por limite de uso");
        };

        assert!(err.is_limit(), "is_limit() deve ser true na saida real");
        assert_eq!(err.to_string(), "Limite esgotado");
        let limit = err.usage_limit().expect("deve conter UsageLimit estruturado");
        assert_eq!(limit.window, LimitName::SevenDay);
        assert_eq!(limit.resets_at, 1795240800);
    });
}

const MAX_TURNS_EMPTY_LINE: &str = r#"{"type":"result","subtype":"error_max_turns","is_error":true,"result":"","session_id":"sess-1"}"#;
const MAX_TURNS_PARTIAL_LINE: &str = r#"{"type":"result","subtype":"error_max_turns","is_error":true,"result":"parcial","session_id":"sess-1"}"#;
const EXECUTION_ERROR_EMPTY_LINE: &str = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"","session_id":"sess-1"}"#;

fn reported_message(line: &str) -> String {
    let (response, limits) = parse_stream(&stream(&[line])).unwrap();
    match into_reply(response, limits) {
        Err(ClaudeError::Reported(message)) => message,
        _ => panic!("deveria virar erro reportado pela CLI"),
    }
}

#[test]
fn limite_de_turnos_sem_texto_vira_mensagem_especifica() {
    assert_eq!(reported_message(MAX_TURNS_EMPTY_LINE), MAX_TURNS_MESSAGE);
}

#[test]
fn limite_de_turnos_com_texto_parcial_preserva_o_texto() {
    assert_eq!(reported_message(MAX_TURNS_PARTIAL_LINE), "parcial");
}

#[test]
fn erro_sem_texto_de_outro_subtipo_mantem_o_subtipo() {
    assert_eq!(
        reported_message(EXECUTION_ERROR_EMPTY_LINE),
        "sem texto (subtype: error_during_execution)"
    );
}

const CUMULATIVE_COST_CLI: &str = r#"
const totals = [0.1061067, 0.6091439, 0.05]
let turn = 0
require('readline').createInterface({ input: process.stdin }).on('line', () => {
  const total_cost_usd = totals[turn++]
  const usage = { input_tokens: 10, output_tokens: 5 }
  console.log(JSON.stringify({ type: 'result', subtype: 'success', is_error: false, result: 'ok', session_id: 's', total_cost_usd, usage }))
})
"#;

#[test]
fn conversa_com_varios_turnos_cobra_so_a_diferenca_do_custo_acumulado() {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-session-cost-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("pasta do teste");
    let script = dir.join("cli.cjs");
    std::fs::write(&script, CUMULATIVE_COST_CLI).expect("cli falsa");
    let node = which::which("node").expect("node");
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime tokio");
    let costs = runtime.block_on(async {
        let args = [script.to_string_lossy().into_owned()];
        let access = crate::claude::Access::TextOnly;
        let mut session =
            crate::claude::LiveSession::open(&node, &args, "", "sonnet", access, None, None).expect("sessão");
        let mut costs = Vec::new();
        for _ in 0..3 {
            let deny = |_| async { crate::claude::PermissionVerdict::Deny(None) };
            let reply = session.send("oi", deny, |_| {}, |_| {}).await.expect("resposta");
            costs.push(reply.usage.and_then(|usage| usage.cost_usd).expect("custo"));
        }
        session.close(std::time::Duration::from_secs(5)).await;
        costs
    });
    let _ = std::fs::remove_dir_all(&dir);

    for (cost, expected) in costs.iter().zip([0.1061067, 0.5030372, 0.05]) {
        assert!((cost - expected).abs() < 1e-9, "{costs:?}");
    }
}

#[test]
fn modelo_do_turno_e_o_da_conversa_principal_e_nao_o_do_subagente() {
    let main = r#"{"type":"assistant","message":{"model":"claude-opus-5-6","usage":{"input_tokens":900}}}"#;
    let subagent = r#"{"type":"assistant","parent_tool_use_id":"t1","message":{"model":"claude-haiku-5-5","usage":{"input_tokens":10}}}"#;
    let result = r#"{"type":"result","subtype":"success","is_error":false,"result":"ok","session_id":"s","total_cost_usd":0.2,"modelUsage":{"claude-haiku-5-5":{"contextWindow":200000},"claude-opus-5-6[1m]":{"contextWindow":1000000}}}"#;
    let (response, limits) = parse_stream(&stream(&[main, subagent, result])).unwrap();
    let usage = into_reply(response, limits).ok().and_then(|reply| reply.usage).expect("uso");

    assert_eq!(usage.model.as_deref(), Some("claude-opus-5-6[1m]"));
    assert_eq!((usage.context_window, usage.context_tokens), (Some(1_000_000), Some(900)));
}
