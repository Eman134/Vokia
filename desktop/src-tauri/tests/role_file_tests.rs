use tokio::process::Command;

use super::{append_role, ROLE_ARGUMENT_MAX_CHARS};

fn arguments(role: &str) -> Vec<String> {
    let mut command = Command::new("claude");
    append_role(&mut command, role);
    command.as_std().get_args().map(|arg| arg.to_string_lossy().into_owned()).collect()
}

#[test]
fn papel_curto_vai_no_argumento_e_vazio_nao_vai() {
    assert_eq!(arguments("revise"), ["--append-system-prompt", "revise"]);
    assert!(arguments("  ").is_empty());
}

#[test]
fn papel_longo_vai_inteiro_por_arquivo_para_caber_na_linha_de_comando() {
    let role = "ção ".repeat(ROLE_ARGUMENT_MAX_CHARS / 2);
    let args = arguments(&role);
    assert_eq!(args[0], "--append-system-prompt-file");
    assert_eq!(std::fs::read_to_string(&args[1]).unwrap(), role);
    std::fs::remove_file(&args[1]).unwrap();
}
