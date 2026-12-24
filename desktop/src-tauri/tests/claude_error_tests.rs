use super::*;

const STACK: &str = "node:internal/errors:496\n    at replyFor (claude.mjs:310:42)\nNode.js v24.19.0";
const LIMIT_JSON: &str =
    r#"{"type":"result","is_error":true,"api_error_status":429,"result":"You've hit your limit"}"#;
const LOGIN_TEXT: &str = "Invalid API key · Please run /login";
const SESSION_SUMMARY: &str = "A sessão da CLI claude foi encerrada.";

fn closed(reason: &str) -> ClaudeError {
    ClaudeError::SessionClosed(reason.to_string()).with_cli("claude")
}

#[test]
fn sessao_encerrada_com_stack_trace_deixa_so_o_resumo_na_primeira_linha() {
    let message = closed(STACK).user_message_in(Locale::PtBr);

    let (summary, details) = message.split_once('\n').expect("a saída técnica vem depois do resumo");
    assert_eq!(summary, SESSION_SUMMARY);
    assert_eq!(details, STACK);
}

#[test]
fn sessao_encerrada_com_texto_de_limite_e_limite_sem_repetir_a_saida_bruta() {
    let error = closed(LIMIT_JSON);

    assert!(error.is_limit());
    assert!(!error.is_session_loss(), "limite não se resolve com retomada automática");
    assert_eq!(error.user_message_in(Locale::PtBr), "Limite esgotado");
}

#[test]
fn sessao_encerrada_com_texto_de_login_e_falha_de_autenticacao() {
    let error = closed(LOGIN_TEXT);

    assert!(error.is_auth_or_billing());
    assert!(!error.is_session_loss());
}

#[test]
fn sessao_encerrada_com_stack_trace_continua_sendo_perda_de_sessao() {
    assert!(closed(STACK).is_session_loss());
    assert!(!closed(STACK).is_limit());
    assert!(!closed(STACK).is_auth_or_billing());
}

#[test]
fn sessao_encerrada_sem_saida_nao_ganha_linha_de_detalhes() {
    assert_eq!(closed("  \n ").user_message_in(Locale::PtBr), SESSION_SUMMARY);
}

#[test]
fn detalhes_muito_longos_ficam_limitados_e_guardam_o_final_da_saida() {
    let long = format!("{}\nultima linha", "x".repeat(DETAILS_MAX_CHARS * 3));

    let message = closed(&long).user_message_in(Locale::PtBr);

    let details = message.split_once('\n').expect("detalhes").1;
    assert!(details.chars().count() <= DETAILS_MAX_CHARS + 1, "{}", details.chars().count());
    assert!(details.starts_with('…'));
    assert!(details.ends_with("ultima linha"));
}

#[test]
fn saida_com_codigo_resume_o_codigo_e_guarda_a_mensagem_nos_detalhes() {
    let with_code = ClaudeError::Exit { code: Some(2), message: STACK.to_string() }.with_cli("claude");
    let interrupted = ClaudeError::Exit { code: None, message: STACK.to_string() }.with_cli("codex");

    assert_eq!(with_code.user_message_in(Locale::PtBr), format!("A CLI claude saiu com código 2.\n{STACK}"));
    assert_eq!(interrupted.user_message_in(Locale::PtBr), format!("A CLI codex foi interrompida.\n{STACK}"));
}

#[test]
fn saida_com_texto_de_limite_segue_como_limite() {
    let error = ClaudeError::Exit { code: Some(1), message: LIMIT_JSON.to_string() };

    assert_eq!(error.user_message_in(Locale::PtBr), "Limite esgotado");
}

#[test]
fn erro_reportado_pela_cli_fica_intacto_para_o_front_reconhecer_o_modelo_invalido() {
    let error = ClaudeError::Reported("Invalid model selection --model \"x\"".to_string()).with_cli("claude");

    assert_eq!(error.user_message_in(Locale::PtBr), error.to_string());
}

#[test]
fn falha_ao_iniciar_a_cli_nao_tem_detalhes() {
    let error = ClaudeError::Spawn(std::io::Error::new(std::io::ErrorKind::NotFound, "sem arquivo"));

    assert!(!error.user_message_in(Locale::PtBr).contains('\n'));
}
