use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use super::support::{rpc, run, send, Request};
use super::*;
use crate::agents::Agent;
use crate::permissions::ExecutionMode;
use crate::state::AppState;

static NEXT_REPO: AtomicU32 = AtomicU32::new(0);
const SHELL: &str = "shell";
const AGENT: &str = "lumen";
const PENDING_POLL: Duration = Duration::from_millis(20);
const PENDING_WAIT: Duration = Duration::from_secs(10);

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn repo() -> Repo {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-mcp-shell-{}-{}",
        std::process::id(),
        NEXT_REPO.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("pasta do repositório");
    git(&dir, &["init", "--quiet"]);
    git(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "--allow-empty", "--quiet", "-m", "inicio"]);
    Repo(dir)
}

fn git(dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git instalado");
    assert!(status.success(), "git {args:?}");
}

fn shell_agent(world: &World, project_id: i64, dir: &Path) -> Caller {
    let slot = ExchangeSlot::default();
    let token = world
        .server
        .register(Binding {
            room_id: None,
            project_id,
            agent: Agent::from_stored(AGENT).expect("agente"),
            agent_name: "Dev".to_string(),
            slot: slot.clone(),
            scope: ToolScope::Worker,
            shell: Some(ShellAccess {
                dir: dir.to_path_buf(),
                grant_per_session: false,
                granted: Arc::default(),
            }),
        })
        .expect("token");
    Caller { token, slot, project_id }
}

fn bypass(world: &World, project_id: i64) {
    world
        .app
        .state::<AppState>()
        .permissions
        .set_mode(world.app.handle(), crate::permissions::ExecutionOrigin::project(project_id), ExecutionMode::Bypass)
        .expect("modo bypass");
}

fn listed_tools(world: &World, who: &Caller) -> Vec<String> {
    let reply = run(send(world.port, &Request::post(world.port, &who.token, rpc(1, "tools/list"))));
    reply.json()["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn comando_da_allowlist_roda_na_pasta_do_agente_sem_pedir_autorizacao() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-allow");
    let dev = shell_agent(&world, project, &repo.0);

    let outcome = world.call(&dev, SHELL, json!({ "commands": ["git status --short", "git rev-parse --is-inside-work-tree"] }));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("$ git status --short\n[exit 0"), "{}", outcome.text);
    assert!(outcome.text.contains("true"), "{}", outcome.text);
}

#[test]
fn pipe_passa_pelo_bash_e_devolve_a_saida_do_encadeamento() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-pipe");
    let dev = shell_agent(&world, project, &repo.0);
    bypass(&world, project);

    let outcome = world.call(&dev, SHELL, json!({ "commands": ["git log --oneline | wc -l"] }));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.lines().any(|line| line.trim() == "1"), "{}", outcome.text);
}

#[test]
fn processo_em_segundo_plano_nao_segura_a_resposta() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-orfao");
    let dev = shell_agent(&world, project, &repo.0);
    bypass(&world, project);

    let started = Instant::now();
    let outcome = world.call(&dev, SHELL, json!({ "commands": ["sleep 20 & echo pronto"] }));

    assert!(started.elapsed() < Duration::from_secs(5), "levou {:?}", started.elapsed());
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("pronto"), "{}", outcome.text);
}

#[test]
fn tempo_esgotado_encerra_o_processo_e_marca_erro() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-timeout");
    let dev = shell_agent(&world, project, &repo.0);
    bypass(&world, project);

    let started = Instant::now();
    let outcome = world.call(&dev, SHELL, json!({ "commands": ["sleep 30"], "timeoutMs": 500 }));

    assert!(started.elapsed() < Duration::from_secs(10), "levou {:?}", started.elapsed());
    assert!(outcome.is_error);
    assert!(outcome.text.contains("tempo esgotado"), "{}", outcome.text);
}

#[test]
fn cancelar_execucao_no_meio_encerra_arvore_do_processo() {
    let repo = repo();
    let marker = repo.0.join("vivo.txt");
    let script = "echo iniciado > vivo.txt; sleep 30; echo terminou >> vivo.txt";

    run(async {
        let handle = tokio::spawn({
            let dir = repo.0.clone();
            async move {
                let _ = crate::shell_runner::run_with_env(&dir, script, Duration::from_secs(60), &[]).await;
            }
        });

        let deadline = Instant::now() + Duration::from_secs(5);
        while !marker.exists() {
            assert!(Instant::now() < deadline, "o processo não iniciou a tempo");
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        handle.abort();
        let _ = handle.await;
    });

    // Se o drop guard não tivesse encerrado a árvore, `sleep 30` continuaria vivo.
    // Damos uma pequena janela para o Windows liberar o arquivo após o taskkill /T /F.
    let contents = std::fs::read_to_string(&marker).expect("arquivo marcador");
    assert!(contents.contains("iniciado"), "{contents}");
    assert!(!contents.contains("terminou"), "{contents}");
}

#[test]
fn saida_grande_e_cortada_no_meio_mantendo_inicio_e_fim() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-cap");
    let dev = shell_agent(&world, project, &repo.0);
    bypass(&world, project);

    let outcome = world.call(&dev, SHELL, json!({ "commands": ["seq 1 50000"] }));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("\n1\n2\n"), "início perdido");
    assert!(outcome.text.contains("50000"), "fim perdido");
    assert!(outcome.text.contains("saída cortada no meio"), "{}", &outcome.text[..200]);
    assert!(outcome.text.len() < 20 * 1024, "{} bytes", outcome.text.len());
}

#[test]
fn lote_roda_em_paralelo_e_responde_na_ordem_enviada() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-lote");
    let dev = shell_agent(&world, project, &repo.0);
    bypass(&world, project);

    // Cada comando só escreve depois de ver os outros dois rodando: em fila, nenhum escreveria.
    let command = |own: &str, word: &str| {
        format!("touch {own}; for i in $(seq 1 100); do [ -f um ] && [ -f dois ] && [ -f tres ] && echo {word} && break; sleep 0.1; done")
    };
    let outcome = world.call(
        &dev,
        SHELL,
        json!({ "commands": [command("um", "primeiro"), command("dois", "segundo"), command("tres", "terceiro")] }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let first = outcome.text.find("primeiro").expect("primeiro");
    let second = outcome.text.find("segundo").expect("segundo");
    let third = outcome.text.find("terceiro").expect("terceiro");
    assert!(first < second && second < third, "{}", outcome.text);
}

#[test]
fn sessao_sem_shell_nao_lista_a_tool_e_recusa_a_chamada() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-leitura");
    let reader = world.agent_with_scope(AGENT, "Dev", project, ToolScope::Worker);
    let dev = shell_agent(&world, project, &repo.0);

    assert!(!listed_tools(&world, &reader).contains(&SHELL.to_string()));
    assert!(listed_tools(&world, &dev).contains(&SHELL.to_string()));
    let outcome = world.call(&reader, SHELL, json!({ "commands": ["git status"] }));
    assert!(outcome.is_error);
    assert!(outcome.text.contains("só encaminha pedidos"), "{}", outcome.text);
}

#[test]
fn planejamento_so_roda_leitura_mesmo_com_o_comando_na_allowlist() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-planejamento");
    let dev = shell_agent(&world, project, &repo.0);
    let origin = crate::permissions::ExecutionOrigin::project(project);
    world.app.state::<AppState>().permissions.set_mode(world.app.handle(), origin, ExecutionMode::Planning).expect("modo");

    let read = world.call(&dev, SHELL, json!({ "commands": ["git status --short"] }));
    assert!(!read.is_error, "{}", read.text);
    let build = world.call(&dev, SHELL, json!({ "commands": ["cargo build --quiet"] }));
    assert!(build.is_error);
    assert!(build.text.contains("plano"), "{}", build.text);
}

#[test]
fn comando_fora_da_allowlist_espera_o_usuario_e_negado_nao_derruba_o_lote() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-manual");
    world
        .app
        .state::<AppState>()
        .permissions
        .set_mode(world.app.handle(), crate::permissions::ExecutionOrigin::project(project), crate::permissions::ExecutionMode::Manual)
        .expect("modo manual");
    let dev = shell_agent(&world, project, &repo.0);
    let handle = world.app.handle().clone();
    let agent = Agent::from_stored(AGENT).expect("agente");
    let denier = std::thread::spawn(move || {
        let broker = &handle.state::<AppState>().permissions;
        let deadline = Instant::now() + PENDING_WAIT;
        while !broker.has_pending(project, &agent) {
            assert!(Instant::now() < deadline, "o pedido de permissão não chegou ao broker");
            std::thread::sleep(PENDING_POLL);
        }
        broker.deny_project(project);
    });

    let outcome = world.call(&dev, SHELL, json!({ "commands": ["git status --short", "echo fora-da-allowlist"] }));
    denier.join().expect("thread que nega");

    assert!(outcome.is_error);
    assert!(outcome.text.contains("$ git status --short\n[exit 0"), "{}", outcome.text);
    assert!(outcome.text.contains("$ echo fora-da-allowlist\n[negado pelo usuário]"), "{}", outcome.text);
    assert!(!outcome.text.contains("\nfora-da-allowlist"), "{}", outcome.text);
}

#[test]
fn argumentos_fora_do_contrato_voltam_com_o_detalhe_para_o_agente() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-args");
    let dev = shell_agent(&world, project, &repo.0);

    let missing = world.call(&dev, SHELL, json!({}));
    assert!(missing.is_error);
    assert!(missing.text.contains("commands"), "{}", missing.text);

    let empty = world.call(&dev, SHELL, json!({ "commands": [] }));
    assert!(empty.is_error);

    let too_many: Vec<Value> = (0..17).map(|_| json!("git status")).collect();
    let crowded = world.call(&dev, SHELL, json!({ "commands": too_many }));
    assert!(crowded.is_error);
}

// Mesma carga do comparativo com o fastsh: `cargo test -- --ignored --nocapture shell_tests::comparativo`.
const BENCH_WORKLOAD: [&str; 12] = [
    "git status --short",
    "git log --oneline -5",
    "pwd",
    "ls desktop/src-tauri/src",
    "rg -c _exec desktop/src-tauri/src/commands",
    "rg -l McpSession desktop/src-tauri/src",
    "rg -n ALLOWLIST desktop/src-tauri/src",
    "fd -e rs . desktop/src-tauri/src | wc -l",
    "wc -l desktop/src-tauri/src/claude/command.rs",
    "head -40 desktop/src-tauri/src/mcp/server.rs",
    "grep -c exposed desktop/src-tauri/src/commands/dispatcher/mod.rs",
    "rg -c useI18n desktop/src --glob *.vue",
];
const BENCH_ROUNDS: usize = 5;

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[samples.len() / 2]
}

#[test]
#[ignore = "benchmark: roda sob demanda"]
fn comparativo_de_tempo_com_um_bash_por_comando() {
    let world = world();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("raiz do repo");
    let project = world.project("shell-bench");
    let dev = shell_agent(&world, project, &root);
    bypass(&world, project);
    let bash = crate::shell_runner::shell_program().expect("Git Bash");

    let spawn_each = median(
        (0..BENCH_ROUNDS)
            .map(|_| {
                let started = Instant::now();
                for command in BENCH_WORKLOAD {
                    std::process::Command::new(bash)
                        .args(["-c", command])
                        .current_dir(&root)
                        .output()
                        .expect("bash");
                }
                started.elapsed()
            })
            .collect(),
    );
    let sequential = median(
        (0..BENCH_ROUNDS)
            .map(|_| {
                let started = Instant::now();
                for command in BENCH_WORKLOAD {
                    let outcome = world.call(&dev, SHELL, json!({ "commands": [command] }));
                    assert!(!outcome.text.contains("[negado"), "{}", outcome.text);
                }
                started.elapsed()
            })
            .collect(),
    );
    let batch = median(
        (0..BENCH_ROUNDS)
            .map(|_| {
                let started = Instant::now();
                world.call(&dev, SHELL, json!({ "commands": BENCH_WORKLOAD }));
                started.elapsed()
            })
            .collect(),
    );
    let orphan_started = Instant::now();
    world.call(&dev, SHELL, json!({ "commands": ["sleep 20 & echo pronto"] }));
    let orphan = orphan_started.elapsed();

    println!("Carga: {} comandos, mediana de {BENCH_ROUNDS} rodadas", BENCH_WORKLOAD.len());
    println!("Git Bash, 1 processo por comando: {spawn_each:?}");
    println!("tool shell, 1 chamada por comando: {sequential:?}");
    println!("tool shell, 1 lote com os 12:     {batch:?}");
    println!("pipe órfão (sleep 20 & echo):     {orphan:?}");
}

fn manual_mode(world: &World, project: i64) {
    world
        .app
        .state::<AppState>()
        .permissions
        .set_mode(world.app.handle(), crate::permissions::ExecutionOrigin::project(project), ExecutionMode::Manual)
        .expect("modo manual");
}

fn save_allowlist(world: &World, patterns: &[&str]) -> Result<(), String> {
    let patterns = patterns.iter().map(|pattern| (*pattern).to_string()).collect();
    crate::commands::command_allowlist::set_command_allowlist_exec(
        world.app.handle(),
        crate::commands::command_allowlist::SetCommandAllowlistArgs { patterns },
    )
    .map(|_| ())
}

#[test]
fn coordenador_le_a_allowlist_padrao_e_nenhum_agente_consegue_altera_la() {
    let world = world();
    let repo = repo();
    let project = world.project("allowlist-read");
    let dev = shell_agent(&world, project, &repo.0);

    let argo = world.agent("argo", "Argo", project);
    assert!(world.command(&dev, "get_command_allowlist", json!({})).is_error, "leitura administrativa é do coordenador");

    let read = world.command(&argo, "get_command_allowlist", json!({}));
    assert!(!read.is_error, "{}", read.text);
    let view: Value = serde_json::from_str(&read.text).expect("json");
    assert_eq!(view["customized"], false);
    assert!(view["patterns"].as_array().unwrap().contains(&json!("git status *")));
    assert_eq!(view["patterns"], view["defaults"]);

    for name in ["set_command_allowlist", "reset_command_allowlist", "add_project_command_rule"] {
        for who in [&dev, &argo] {
            let denied = world.command(who, name, json!({ "patterns": ["rm *"], "projectId": project, "command": "rm *" }));
            assert!(denied.is_error, "{name}: {}", denied.text);
        }
    }
    let after = world.command(&argo, "get_command_allowlist", json!({}));
    assert_eq!(serde_json::from_str::<Value>(&after.text).unwrap()["customized"], false);
}

#[test]
fn lista_do_usuario_decide_o_que_roda_sem_pedir_e_restaurar_volta_ao_padrao() {
    let world = world();
    let repo = repo();
    let project = world.project("allowlist-custom");
    manual_mode(&world, project);
    let dev = shell_agent(&world, project, &repo.0);
    let argo = world.agent("argo", "Argo", project);

    save_allowlist(&world, &["echo *"]).expect("lista válida");
    let view: Value = serde_json::from_str(&world.command(&argo, "get_command_allowlist", json!({})).text).unwrap();
    assert_eq!(view["customized"], true);
    assert_eq!(view["patterns"], json!(["echo *"]));
    let ran = world.call(&dev, SHELL, json!({ "commands": ["echo liberado-pelo-usuario"] }));
    assert!(!ran.is_error, "{}", ran.text);
    assert!(ran.text.contains("liberado-pelo-usuario"), "{}", ran.text);

    crate::commands::command_allowlist::reset_command_allowlist_exec(world.app.handle()).expect("restaurar");
    let view: Value = serde_json::from_str(&world.command(&argo, "get_command_allowlist", json!({})).text).unwrap();
    assert_eq!(view["customized"], false);
    assert_eq!(view["patterns"], view["defaults"]);
    let ran = world.call(&dev, SHELL, json!({ "commands": ["git status --short"] }));
    assert!(!ran.is_error, "{}", ran.text);
}

#[test]
fn entrada_invalida_recusa_a_lista_inteira_e_mantem_a_anterior() {
    let world = world();
    save_allowlist(&world, &["make *"]).expect("lista válida");
    for entry in ["*", "git status; rm -rf x", "cargo test | tee x", "FOO=1 cargo test *"] {
        assert!(save_allowlist(&world, &["make *", entry]).is_err(), "{entry}");
    }
    let view = crate::commands::command_allowlist::get_command_allowlist_exec(world.app.handle()).unwrap();
    assert_eq!(view.patterns, vec!["make *".to_string()]);
}

#[test]
fn regra_manual_do_projeto_libera_o_comando_so_nesse_projeto() {
    let world = world();
    let repo = repo();
    let one = world.project("rule-one");
    let two = world.project("rule-two");
    let rule = |project, command: &str| {
        crate::commands::command_allowlist::add_project_command_rule_exec(
            world.app.handle(),
            crate::commands::command_allowlist::AddProjectCommandRuleArgs { project_id: project, command: command.to_string() },
        )
    };
    rule(one, "echo *").expect("regra de raiz");
    assert!(rule(one, "cargo test *").is_err(), "regra deve ser exata ou de raiz");
    assert!(rule(one, "a; b").is_err());
    let db = world.db();
    assert!(db.has_permission_rule(one, "Bash", "echo *").unwrap());
    assert!(!db.has_permission_rule(two, "Bash", "echo *").unwrap());
    drop(repo);
}

#[test]
fn planejamento_bloqueia_mutacoes_de_workspace_e_write_workspace_file_e_ui_only() {
    let world = world();
    let repo = repo();
    let project = world
        .db()
        .insert_project(&crate::db::NewProject {
            name: "plan-ws",
            symbol: "folder",
            description: "",
            path: &repo.0.display().to_string(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto")
        .id;
    let file = repo.0.join("nota.txt");
    std::fs::write(&file, "original").expect("escrever arquivo");
    let argo = world.agent("argo", "Argo", project);
    let origin = crate::permissions::ExecutionOrigin::project(project);
    world
        .app
        .state::<AppState>()
        .permissions
        .set_mode(world.app.handle(), origin, ExecutionMode::Planning)
        .expect("modo planning");

    let ui_only = world.command(
        &argo,
        "write_workspace_file",
        json!({ "projectId": project, "relativePath": "nota.txt", "content": "alterado" }),
    );
    assert!(ui_only.is_error, "{}", ui_only.text);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "original");

    let deleted = world.command(
        &argo,
        "delete_workspace_file",
        json!({ "projectId": project, "relativePath": "nota.txt" }),
    );
    assert!(deleted.is_error, "{}", deleted.text);
    assert!(deleted.text.contains("plano"), "{}", deleted.text);
    assert!(file.exists());
}

#[test]
fn prototype_export_pede_confirmacao_para_caminho_fora_do_projeto() {
    let world = world();
    let repo = repo();
    let project = world
        .db()
        .insert_project(&crate::db::NewProject {
            name: "proto-sandbox",
            symbol: "folder",
            description: "",
            path: &repo.0.display().to_string(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto")
        .id;
    let argo = world.agent("argo", "Argo", project);
    let created = world.command(
        &argo,
        "create_artifact",
        json!({ "projectId": project, "kind": "prototipo", "title": "App" }),
    );
    assert!(!created.is_error, "{}", created.text);
    let id = serde_json::from_str::<Value>(&created.text).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let traversal = world.command(
        &argo,
        "prototype_export",
        json!({ "projectId": project, "id": id, "dir": "../fora" }),
    );
    assert!(!traversal.is_error, "{}", traversal.text);
    assert!(traversal.text.contains("awaiting_user_confirmation"), "{}", traversal.text);

    let outside = world.command(
        &argo,
        "prototype_export",
        json!({ "projectId": project, "id": id, "dir": world.dir.join("externo").display().to_string() }),
    );
    assert!(!outside.is_error, "{}", outside.text);
    assert!(outside.text.contains("awaiting_user_confirmation"), "{}", outside.text);
}

#[test]
fn tools_call_em_sessao_sem_projeto_faz_fallback_para_comando_global() {
    let world = world();
    let argo = world.agent("argo", "Argo", 0);

    let outcome = world.call(&argo, "app:list_projects", json!({}));
    assert!(!outcome.is_error, "{}", outcome.text);
}

#[test]
fn bypass_nunca_pula_confirmacao_de_comandos_globais_destrutivos() {
    let world = world();
    let project = world.project("never-bypass");
    let argo = world.agent("argo", "Argo", project);
    bypass(&world, project);

    let outcome = world.command(&argo, "delete_project", json!({ "id": project }));
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("awaiting_user_confirmation"), "{}", outcome.text);
}

#[test]
fn shell_remove_sequencias_osc_terminadas_e_nao_terminadas() {
    let world = world();
    let repo = repo();
    let project = world.project("shell-osc");
    let dev = shell_agent(&world, project, &repo.0);
    bypass(&world, project);

    let outcome = world.call(
        &dev,
        SHELL,
        json!({ "commands": ["printf '\\033]8;;https://example.com\\007link\\033]8;;\\007\\n\\033]8;;truncado\\nproxima\\n'"] }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    let body = outcome.text.split_once("]\n").map_or("", |(_, rest)| rest);
    assert!(body.contains("link"), "{body}");
    assert!(body.contains("proxima"), "{body}");
    assert!(!body.contains("]8;;"), "{body}");
}
