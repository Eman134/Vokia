use super::split_marked_decision;

#[test]
fn linha_decisao_vira_cartao_e_sai_do_texto() {
    let reply = "Escolha abaixo.\n\n#decisao escolha|Moeda|Qual usar?|Real (BRL);Dólar (USD)".to_string();
    let (text, decision) = split_marked_decision(reply);
    assert_eq!(text, "Escolha abaixo.");
    let decision = decision.expect("cartão");
    assert_eq!(decision.title, "Moeda");
    assert_eq!(decision.options, ["Real (BRL)", "Dólar (USD)"]);
}

#[test]
fn so_a_linha_decisao_deixa_o_titulo_como_mensagem() {
    let (text, decision) = split_marked_decision("#decisao escolha|Moeda|Qual usar?|Real;Dólar".to_string());
    assert_eq!(text, "Moeda");
    assert!(decision.is_some());
}

#[test]
fn linha_malformada_continua_visivel() {
    let reply = "#decisao inexistente|Moeda||".to_string();
    let (text, decision) = split_marked_decision(reply.clone());
    assert_eq!(text, reply);
    assert!(decision.is_none());
}

#[test]
fn direct_fallback_decision_parses_choice_and_ignores_cancel() {
    let payload = super::DirectFallbackPayload {
        cwd_override: Some("C:/repo".into()),
        choices: vec![super::DirectFallbackChoice {
            label: "Usar Codex · gpt-5".into(),
            cli: "codex".into(),
            model: "gpt-5".into(),
            reasoning_effort: Some("high".into()),
        }],
    };
    let request = format!(
        "{}{}",
        super::DIRECT_FALLBACK_PREFIX,
        serde_json::to_string(&payload).unwrap()
    );
    assert!(super::is_direct_fallback_decision(&request));
    assert!(super::parse_direct_fallback_answer(&request, "Cancelar").is_none());
    let resolved = super::parse_direct_fallback_answer(&request, "Usar Codex · gpt-5")
        .expect("choice");
    assert_eq!(resolved.choice.cli, "codex");
    assert_eq!(resolved.choice.model, "gpt-5");
    assert_eq!(resolved.choice.reasoning_effort.as_deref(), Some("high"));
    assert_eq!(resolved.cwd_override.as_deref(), Some("C:/repo"));
}
