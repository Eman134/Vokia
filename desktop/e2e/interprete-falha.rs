// Substitui o programa real atrás do shim nos E2E do estado "enviando": login passa, qualquer outra chamada (interpretador) sai com erro.
use std::env;
use std::process::exit;

const FAILURE_CODE: i32 = 1;

fn main() {
    let first = env::args().nth(1);
    if first.as_deref() == Some("auth") {
        println!("{{\"loggedIn\":true}}");
        return;
    }
    eprintln!("interpretador indisponível (falha simulada)");
    exit(FAILURE_CODE);
}
