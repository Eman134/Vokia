// Executável chamado como `claude` pelo app durante os roteiros da Etapa 6R-2.
// Um .cmd não serve: o Rust recusa argumentos com aspas passados a arquivos em lote, e o papel do interpretador tem aspas.
use std::env;
use std::process::{exit, Command};

fn main() {
    let shim = env::current_exe().expect("caminho do executável do shim");
    let script = shim.with_file_name("claude.mjs");
    let status = Command::new("node")
        .arg(script)
        .args(env::args_os().skip(1))
        .status()
        .expect("não foi possível executar node");
    exit(status.code().unwrap_or(1));
}
