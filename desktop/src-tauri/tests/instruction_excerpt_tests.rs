use super::InstructionExcerpt;

#[test]
fn texto_que_cabe_passa_inteiro() {
    let excerpt = InstructionExcerpt::of("# Regras\n\n- uma\n", 100);
    assert_eq!(excerpt.text, "# Regras\n\n- uma");
    assert!(!excerpt.truncated && excerpt.omitted.is_empty());
}

#[test]
fn corte_preserva_secoes_inteiras_e_lista_as_que_sairam() {
    let long = "x".repeat(200);
    let text = format!("# Intro\ncurta\n## Grande\n{long}\n## Git\nusar develop\n");
    let excerpt = InstructionExcerpt::of(&text, 80);
    assert!(excerpt.text.contains("usar develop"), "{}", excerpt.text);
    assert!(!excerpt.text.contains("xx"));
    assert_eq!(excerpt.omitted, ["Grande"]);
    assert!(excerpt.truncated);
    assert_eq!(excerpt.total_chars, text.trim().chars().count());
}

#[test]
fn comentario_dentro_de_bloco_de_codigo_nao_vira_secao() {
    let text = format!("# Uso\n```sh\n# instala\nnpm i\n```\n## Resto\n{}", "y".repeat(100));
    let excerpt = InstructionExcerpt::of(&text, 60);
    assert_eq!(excerpt.omitted, ["Resto"]);
    assert!(excerpt.text.contains("# instala"));
}

#[test]
fn arquivo_de_secao_unica_nao_sai_vazio_nem_quebra_acento() {
    let excerpt = InstructionExcerpt::of(&"ção".repeat(50), 10);
    assert_eq!(excerpt.text.chars().count(), 10);
    assert!(excerpt.truncated);
}
