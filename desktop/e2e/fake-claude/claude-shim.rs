// Executável chamado como `claude` pelo app durante os roteiros da Etapa 6R-2.
// Um .cmd não serve: o Rust recusa argumentos com aspas passados a arquivos em lote, e o papel do interpretador tem aspas.
use std::env;
use std::path::PathBuf;
use std::process::{exit, Command};

fn main() {
    // Compilado fora de `fake-claude/`, o shim precisa do caminho do roteiro, que lê fixtures pela própria pasta.
    let script = option_env!("E2E_SHIM_SCRIPT").map(PathBuf::from).unwrap_or_else(|| {
        env::current_exe().expect("caminho do executável do shim").with_file_name("claude.mjs")
    });
    let status = Command::new("node")
        .arg(script)
        .args(env::args_os().skip(1))
        .status()
        .expect("não foi possível executar node");
    exit(status.code().unwrap_or(1));
}
