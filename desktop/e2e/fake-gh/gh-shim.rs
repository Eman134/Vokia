// Executável chamado como `gh` pelo app durante o E2E da Etapa 11 (projetos). Não fala com a rede.
// O cenário vem do arquivo GH_SHIM_DIR/scenario.txt, lido a cada chamada: assim muda sem reiniciar o app.
// Cenários: ok, sem-login, repo-inexistente, gh-falha, clone-falha e demora:<segundos> (espera antes de clonar).
// Cada chamada é registrada em GH_SHIM_DIR/calls.log: "<diretório atual>|<argumentos>".
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::{exit, Command};
use std::thread::sleep;
use std::time::Duration;

const DEFAULT_BRANCH: &str = "main";
const EXTRA_BRANCH: &str = "feature";
const EMPTY_REPO_NAME: &str = "vazio";
const DELAY_PREFIX: &str = "demora:";

fn git(dir: &PathBuf, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=shim", "-c", "user.email=shim@example.com"])
        .args(args)
        .status()
        .expect("git precisa estar no PATH");
    if !status.success() {
        exit(70);
    }
}

fn make_repo(dir: &PathBuf, empty: bool) {
    fs::create_dir_all(dir).expect("criar destino do clone");
    git(dir, &["init", "-b", DEFAULT_BRANCH]);
    if !empty {
        git(dir, &["commit", "--allow-empty", "-m", "init"]);
        git(dir, &["branch", EXTRA_BRANCH]);
    }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    exit(1);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let dir = PathBuf::from(env::var("GH_SHIM_DIR").expect("GH_SHIM_DIR"));
    let scenario = fs::read_to_string(dir.join("scenario.txt")).unwrap_or_default();
    let scenario = scenario.trim();
    let cwd = env::current_dir().expect("diretório atual");
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("calls.log"))
        .expect("calls.log");
    writeln!(log, "{}|{}", cwd.display(), args.join(" ")).expect("registrar chamada");

    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["auth", "status"] => {
            if scenario == "sem-login" {
                fail("You are not logged into any GitHub hosts. To log in, run: gh auth login");
            }
        }
        ["repo", "view", full, ..] => {
            if scenario == "gh-falha" {
                fail("gh: erro interno simulado");
            }
            if scenario == "repo-inexistente" || full.contains("inexistente") {
                fail("GraphQL: Could not resolve to a Repository with the name 'x'. (repository)");
            }
            let (owner, name) = full.split_once('/').expect("owner/nome");
            let branch = if name == EMPTY_REPO_NAME {
                "null".to_string()
            } else {
                format!("{{\"name\":\"{DEFAULT_BRANCH}\"}}")
            };
            println!(
                "{{\"nameWithOwner\":\"{full}\",\"name\":\"{name}\",\"defaultBranchRef\":{branch},\"isFork\":false,\"url\":\"https://github.com/{owner}/{name}\"}}"
            );
        }
        ["repo", "clone", full, destination] => {
            if let Some(seconds) = scenario.strip_prefix(DELAY_PREFIX) {
                sleep(Duration::from_secs(seconds.parse().expect("segundos")));
            }
            let target = PathBuf::from(destination);
            if scenario == "clone-falha" {
                fs::create_dir_all(&target).expect("resíduo do clone");
                fs::write(target.join("parcial.txt"), "clone interrompido").expect("resíduo");
                fail("fatal: unable to access 'https://github.com/x/y.git/': Could not resolve host: github.com");
            }
            let name = full.split_once('/').expect("owner/nome").1;
            make_repo(&target, name == EMPTY_REPO_NAME);
        }
        ["repo", "fork", full, "--clone"] => {
            let name = full.split_once('/').expect("owner/nome").1;
            make_repo(&cwd.join(name), name == EMPTY_REPO_NAME);
        }
        _ => fail(&format!("gh-shim: comando não suportado: {}", args.join(" "))),
    }
}
