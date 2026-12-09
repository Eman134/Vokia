use super::{allowlisted, needs_shell};

#[test]
fn regra_exata_nao_aceita_argumentos_extras() {
    assert!(allowlisted("git diff"));
    assert!(!allowlisted("git diff --output=/tmp/x"));
    assert!(!allowlisted("git branch novo"));
    assert!(!allowlisted("ls ../.."));
}

#[test]
fn regra_por_prefixo_exige_argumento_separado_por_espaco() {
    assert!(allowlisted("cargo test --quiet"));
    assert!(allowlisted("git status --short"));
    assert!(!allowlisted("cargo testx"));
    assert!(!allowlisted("cargo test"));
}

#[test]
fn encadeamento_ou_redirecionamento_tira_o_comando_da_allowlist() {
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
        assert!(!allowlisted(command), "{command}");
    }
}

#[test]
fn sintaxe_de_shell_mesmo_entre_aspas_vai_para_o_shell() {
    assert!(needs_shell("rg -n 'a|b' src"));
    assert!(needs_shell("echo *.rs"));
    assert!(needs_shell("RUST_LOG=debug cargo run"));
    assert!(!needs_shell("git log --oneline -5"));
    assert!(!needs_shell("rg -n \"fn main\" src"));
}
