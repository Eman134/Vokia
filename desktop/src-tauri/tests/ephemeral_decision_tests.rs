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
