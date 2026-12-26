use super::cli_session_id_of;

#[test]
fn extrai_o_id_da_cli_do_valor_gravado_pelo_agente() {
    assert_eq!(cli_session_id_of("claude:sonnet::abc-123").as_deref(), Some("abc-123"));
    assert_eq!(cli_session_id_of("codex:gpt-5:item-1:thread-9").as_deref(), Some("thread-9"));
    assert_eq!(cli_session_id_of("abc-123").as_deref(), Some("abc-123"));
    assert_eq!(cli_session_id_of("claude:sonnet::"), None);
}
