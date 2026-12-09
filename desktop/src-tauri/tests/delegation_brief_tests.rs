// Formas de falha: seção fora de ordem ou ausente; campo obrigatório vazio aceito; texto gigante (código, números de
// linha) aceito e cortado em silêncio; aviso exigindo campos de trabalho; linha `@Nome:` sem retorno; pedido de
// pesquisa deixando de ser reconhecido pela rota de modelo.
use super::*;

const ROLE: &str = "Você é Lira, Roteirista de Vídeo";

fn full() -> BriefFields {
    BriefFields {
        what: Some("Escrever o roteiro do T3".to_string()),
        why: Some("O usuário pediu um vídeo infantil de até 1 min".to_string()),
        where_: Some("docs/roteiros/T3/roteiro.md".to_string()),
        when: Some("Depois da triagem; o Frame usa o roteiro".to_string()),
        task: "Roteiro em 8 cenas com Lola, Pipoca, Tico e Nino".to_string(),
        done: Some("Cenas somam no máximo 60s".to_string()),
        limits: Some("Não tocar em código".to_string()),
        returns: Some("Devolva ao Marco o resumo das cenas e marque o critério c1".to_string()),
    }
}

#[test]
fn render_monta_as_cinco_secoes_na_ordem_com_tipo_e_card() {
    let text = full().render(ROLE, Some("implementar"), Some("T3"));

    // Cada seção abre linha própria; as instruções citam <tarefa> no meio do texto.
    let order: Vec<usize> = ["<papel>", "\n<instrucoes>", "\n<4w>", "\n<tarefa", "\n<retorno>"]
        .iter()
        .map(|tag| text.find(tag).unwrap_or_else(|| panic!("falta {tag}: {text}")))
        .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
    assert!(text.contains("<tarefa tipo=\"implementar\" card=\"T3\">"), "{text}");
    assert!(text.contains("O quê: Escrever o roteiro do T3"), "{text}");
    assert!(text.contains("Quando: Depois da triagem"), "{text}");
    assert!(text.contains("Pronto quando: Cenas somam no máximo 60s"), "{text}");
    assert!(text.contains("Limites: Não tocar em código"), "{text}");
    assert!(text.contains(ROLE), "{text}");
}

#[test]
fn campo_obrigatorio_vazio_e_recusado_com_o_nome_do_campo() {
    for (name, brief) in [
        ("what", BriefFields { what: None, ..full() }),
        ("why", BriefFields { why: Some("  ".to_string()), ..full() }),
        ("done", BriefFields { done: None, ..full() }),
        ("returns", BriefFields { returns: None, ..full() }),
        ("task", BriefFields { task: " ".to_string(), ..full() }),
    ] {
        let error = brief.validate(false).expect_err(name);
        assert!(error.starts_with(&format!("Informe o campo {name} ")), "{error}");
    }
    assert!(BriefFields { where_: None, when: None, limits: None, ..full() }.validate(false).is_ok());
}

#[test]
fn campo_acima_do_limite_e_recusado_sem_cortar() {
    let brief = BriefFields {
        task: "x".repeat(TASK_MAX_CHARS + 1),
        ..full()
    };

    let error = brief.validate(false).expect_err("tarefa longa");

    assert!(error.starts_with("O campo task passa de 1200 caracteres (1201)"), "{error}");
    assert!(error.contains("sem colar código"), "{error}");
}

#[test]
fn aviso_exige_so_a_tarefa() {
    assert!(BriefFields::from_task("Card T3: Marco começou").validate(true).is_ok());
    assert!(BriefFields::from_task("  ").validate(true).is_err());
}

#[test]
fn texto_livre_vira_tarefa_com_retorno_padrao_e_sem_4w() {
    let text = BriefFields::from_task("Revise o login").render(ROLE, None, None);

    assert!(text.contains("<tarefa>\nRevise o login\n</tarefa>"), "{text}");
    assert!(text.contains(&format!("<retorno>{DEFAULT_RETURNS}</retorno>")), "{text}");
    assert!(!text.contains("<4w>"), "{text}");
}

#[test]
fn pedido_de_pesquisa_e_reconhecido_pelo_tipo_da_tarefa() {
    let research = full().render(ROLE, Some("pesquisar"), Some("T3"));
    let build = full().render(ROLE, Some("implementar"), Some("T3"));

    assert!(is_brief_of_kind(&research, "pesquisar"));
    assert!(!is_brief_of_kind(&build, "pesquisar"));
}

#[test]
fn resumo_do_papel_longo_e_cortado_com_reticencias() {
    let long = "a".repeat(ROLE_MAX_CHARS + 50);

    let cut = truncated(&long, ROLE_MAX_CHARS);

    assert_eq!(cut.chars().count(), ROLE_MAX_CHARS);
    assert!(cut.ends_with(ELLIPSIS));
}

#[test]
fn varios_campos_obrigatorios_ausentes_sao_listados_na_mesma_mensagem() {
    let brief = BriefFields {
        what: None,
        why: Some(" ".to_string()),
        done: None,
        returns: None,
        ..full()
    };

    let error = brief.validate(false).expect_err("campos ausentes");

    assert!(error.starts_with("Informe o campo what da delegação:"), "{error}");
    assert!(
        error.contains("Campos obrigatórios também ausentes: why, done, returns."),
        "{error}"
    );
}

#[test]
fn notify_true_aceita_apenas_task_enquanto_notify_false_exige_brief_completo() {
    let minimal = BriefFields::from_task("Aviso rápido");

    assert!(minimal.validate(true).is_ok());
    let error = minimal.validate(false).expect_err("sem notify exige brief");
    assert!(error.contains("what"), "{error}");
    assert!(error.contains("why, done, returns"), "{error}");
}

#[test]
fn strip_resume_remove_papel_e_instrucoes_fixas_mantendo_4w_tarefa_limites_e_retorno() {
    let rendered = full().render(ROLE, Some("implementar"), Some("T3"));
    let resumed = strip_resume_redundant_sections(&rendered);

    assert!(!resumed.contains("<papel>"), "{resumed}");
    assert!(!resumed.contains(ROLE), "{resumed}");
    assert!(!resumed.contains("<instrucoes>"), "{resumed}");
    assert!(!resumed.contains(INSTRUCTIONS), "{resumed}");
    assert!(resumed.contains("<limites>Não tocar em código</limites>"), "{resumed}");
    assert!(resumed.contains("<4w>"), "{resumed}");
    assert!(resumed.contains("O quê: Escrever o roteiro do T3"), "{resumed}");
    assert!(resumed.contains("<tarefa tipo=\"implementar\" card=\"T3\">"), "{resumed}");
    assert!(resumed.contains("Pronto quando: Cenas somam no máximo 60s"), "{resumed}");
    assert!(resumed.contains("<retorno>"), "{resumed}");

    let without_limits = BriefFields { limits: None, ..full() }.render(ROLE, None, None);
    let resumed_no_limits = strip_resume_redundant_sections(&without_limits);
    assert!(!resumed_no_limits.contains("<papel>"), "{resumed_no_limits}");
    assert!(!resumed_no_limits.contains("<instrucoes>"), "{resumed_no_limits}");
    assert!(!resumed_no_limits.contains("<limites>"), "{resumed_no_limits}");
    assert!(resumed_no_limits.contains("<4w>"), "{resumed_no_limits}");
    assert!(resumed_no_limits.contains("<tarefa>"), "{resumed_no_limits}");
    assert!(resumed_no_limits.contains("<retorno>"), "{resumed_no_limits}");

    assert_eq!(strip_resume_redundant_sections("Apenas texto simples"), "Apenas texto simples");
}
