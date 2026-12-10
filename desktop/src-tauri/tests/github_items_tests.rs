use super::*;

fn reference(target: &str, kind: Option<GithubItemKind>) -> Option<ItemReference> {
    Some(ItemReference {
        target: target.to_string(),
        kind,
    })
}

#[test]
fn numero_com_ou_sem_cerquilha_vira_referencia_de_tipo_ambiguo() {
    assert_eq!(parse_reference("12"), reference("12", None));
    assert_eq!(parse_reference("  #12 "), reference("12", None));
}

#[test]
fn link_de_issue_e_de_pr_define_o_tipo_e_descarta_o_resto_do_caminho() {
    assert_eq!(
        parse_reference("https://github.com/acme/app/issues/7"),
        reference("https://github.com/acme/app/issues/7", Some(GithubItemKind::Issue))
    );
    assert_eq!(
        parse_reference("https://github.com/acme/app/pull/42/files"),
        reference("https://github.com/acme/app/pull/42", Some(GithubItemKind::Pr))
    );
    assert_eq!(
        parse_reference("https://github.com/acme/app/pull/42/"),
        reference("https://github.com/acme/app/pull/42", Some(GithubItemKind::Pr))
    );
}

#[test]
fn texto_que_nao_e_issue_nem_pr_do_github_e_recusado() {
    for raw in [
        "",
        "#",
        "abc",
        "#12a",
        "https://gitlab.com/acme/app/issues/7",
        "https://github.com/acme/app/discussions/7",
        "https://github.com/acme/app/issues/sete",
        "https://github.com/acme/app",
        "--help",
    ] {
        assert_eq!(parse_reference(raw), None, "{raw:?} deveria ser recusado");
    }
}

#[test]
fn branch_sugerida_de_issue_usa_numero_e_titulo_em_minusculas_sem_pontuacao() {
    assert_eq!(
        suggested_branch(GithubItemKind::Issue, 12, "Login falha: sessão expira!", None),
        "vokia/12-login-falha-sess-o-expira"
    );
}

#[test]
fn branch_sugerida_corta_titulo_longo_e_nao_termina_em_hifen() {
    let branch = suggested_branch(GithubItemKind::Issue, 3, &"palavra ".repeat(20), None);
    let slug = branch.strip_prefix("vokia/3-").expect("prefixo com número");
    assert!(slug.len() <= 40, "{slug}");
    assert!(!slug.ends_with('-'), "{slug}");
}

#[test]
fn titulo_sem_letra_ou_numero_ascii_fica_so_com_o_numero() {
    assert_eq!(suggested_branch(GithubItemKind::Issue, 9, "!!! ???", None), "vokia/9");
}

#[test]
fn branch_sugerida_de_pr_e_a_branch_do_proprio_pr() {
    assert_eq!(
        suggested_branch(GithubItemKind::Pr, 42, "Qualquer", Some("feat/login")),
        "feat/login"
    );
}
