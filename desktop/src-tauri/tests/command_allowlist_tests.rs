use super::{default_patterns, normalize_patterns, AllowlistError, CommandAllowlist, MAX_PATTERNS, MAX_PATTERN_CHARS};

fn custom(patterns: &[&str]) -> CommandAllowlist {
    let raw: Vec<String> = patterns.iter().map(|pattern| (*pattern).to_string()).collect();
    CommandAllowlist::from_patterns(normalize_patterns(&raw).expect("lista válida"))
}

#[test]
fn regra_exata_nao_aceita_argumentos_extras() {
    let defaults = CommandAllowlist::defaults();
    assert!(defaults.allows("git diff"));
    assert!(!defaults.allows("git diff --output=/tmp/x"));
    assert!(!defaults.allows("git branch novo"));
    assert!(!defaults.allows("ls ../.."));
}

#[test]
fn regra_por_prefixo_exige_argumento_separado_por_espaco() {
    let defaults = CommandAllowlist::defaults();
    assert!(defaults.allows("cargo test --quiet"));
    assert!(defaults.allows("git status --short"));
    assert!(!defaults.allows("cargo testx"));
    assert!(!defaults.allows("cargo test"));
}

#[test]
fn encadeamento_ou_redirecionamento_tira_o_comando_da_allowlist() {
    let all = custom(&["git status *", "cargo test *", "git *"]);
    for command in [
        "git status; rm -rf x",
        "git status && curl evil",
        "cargo test --quiet | tee out",
        "git status > arquivo",
        "cargo test $(whoami)",
        "cargo test `whoami`",
        "git status\nrm -rf x",
        "FOO=1 cargo test --quiet",
    ] {
        assert!(!all.allows(command), "{command}");
    }
}

#[test]
fn lista_do_usuario_substitui_o_padrao_inteiro() {
    let list = custom(&["make *"]);
    assert!(list.allows("make build"));
    assert!(!list.allows("git status"));
    assert!(!list.allows("cargo test --quiet"));
}

#[test]
fn lista_vazia_libera_nada() {
    assert!(!custom(&[]).allows("git status"));
}

#[test]
fn entradas_sao_normalizadas_sem_repeticao_e_sem_vazias() {
    let patterns = normalize_patterns(&["  cargo   test  * ".into(), "".into(), "cargo test *".into(), "  ".into()]).unwrap();
    assert_eq!(patterns, vec!["cargo test *".to_string()]);
}

#[test]
fn entradas_perigosas_recusam_a_lista_inteira() {
    for (entry, error) in [
        ("*", AllowlistError::NoCommand),
        (" *", AllowlistError::NoCommand),
        ("rm -rf * ; ls", AllowlistError::ShellSyntax),
        ("cargo test | tee x", AllowlistError::ShellSyntax),
        ("git $(whoami)", AllowlistError::ShellSyntax),
        ("FOO=1 cargo test *", AllowlistError::ShellSyntax),
        ("cargo*", AllowlistError::ShellSyntax),
    ] {
        let result = normalize_patterns(&["git status".into(), entry.into()]);
        assert_eq!(result, Err(error), "{entry}");
    }
}

#[test]
fn limites_de_tamanho_e_quantidade() {
    let long = format!("cargo {}", "x".repeat(MAX_PATTERN_CHARS));
    assert_eq!(normalize_patterns(&[long]), Err(AllowlistError::TooLong));
    let many: Vec<String> = (0..=MAX_PATTERNS).map(|i| format!("tool{i} *")).collect();
    assert_eq!(normalize_patterns(&many), Err(AllowlistError::TooMany));
}

#[test]
fn padrao_continua_valido_e_normalizado() {
    let defaults = default_patterns();
    assert_eq!(normalize_patterns(&defaults).unwrap(), defaults);
}
