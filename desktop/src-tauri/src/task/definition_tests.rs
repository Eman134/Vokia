use super::*;

#[test]
fn cls1_classifica_saudacao_pergunta_e_pedidos_de_trabalho() {
    for request in ["Oi", "Obrigado", "O que esse projeto faz?", "Como criar um card?", "Qual foi o último commit?", "What does this PR change?"] {
        assert_eq!(classify_request(request), TaskKind::Conversa, "{request}");
    }
    for request in [
        "Crie um card de login",
        "/plano revisar o fluxo",
        "Implemente o filtro",
        "Testar a conexão",
        "Corrigir bug no login",
        "Pode criar um card de login?",
        "Como está o login? Corrija o que faltar.",
    ] {
        assert_eq!(classify_request(request), TaskKind::Demanda, "{request}");
    }
}
