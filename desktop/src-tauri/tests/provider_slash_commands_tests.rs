use super::CommandInvocation;

// Falhas cobertas: caminho absoluto ou texto comum tratado como comando; argumentos em várias linhas cortados.
#[test]
fn so_o_nome_apos_a_barra_inicial_vira_comando() {
    let parsed = CommandInvocation::parse("  /plugin:review-pr  alvo\nsegunda linha ").unwrap();
    assert_eq!((parsed.name.as_str(), parsed.args.as_str()), ("plugin:review-pr", "alvo\nsegunda linha"));
    assert_eq!(parsed.text(), "/plugin:review-pr alvo\nsegunda linha");
    assert_eq!(CommandInvocation::parse("/compact").unwrap().text(), "/compact");
    for text in ["/usr/bin/node falhou", "/", "/ review", "//", "use /review", "/*glob", ""] {
        assert_eq!(CommandInvocation::parse(text), None, "{text}");
    }
}
