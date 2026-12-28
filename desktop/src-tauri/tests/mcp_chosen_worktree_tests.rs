// O worktree escolhido no composer é a pasta em que o agente realmente roda: a CLI falsa anota onde foi aberta.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::Manager;

use super::card_workspace_tests::{git_in, scenario, Scenario};
use super::support::{use_fake_claude, FakeCli};

const CWD_LOG: &str = "cwd.txt";
const AGENT: &str = "argo";
const WORKTREE_SUFFIX: &str = "-wt-chosen";
const DELEGATE_MARKER: &str = "delegar.flag";
const TURN_TIMEOUT: Duration = Duration::from_secs(20);
const QUIET_PERIOD: Duration = Duration::from_secs(1);
// Sem runId o turno roda dentro da chamada MCP e estoura a pilha da thread em build de debug.
static NEXT_RUN: AtomicU64 = AtomicU64::new(1);

fn cwd_recording_cli() -> FakeCli {
    let answer = |text: &str| json!({ "type": "result", "subtype": "success", "result": text, "is_error": false }).to_string();
    FakeCli::from_source(&format!(
        r#"use std::io::Write;
fn main() {{
    let exe = std::env::current_exe().unwrap();
    let cwd = std::env::current_dir().unwrap();
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(exe.with_file_name({CWD_LOG:?})).unwrap();
    writeln!(log, "{{}}", cwd.display()).unwrap();
    let delegate = cwd.to_string_lossy().ends_with({WORKTREE_SUFFIX:?}) && std::fs::remove_file(exe.with_file_name({DELEGATE_MARKER:?})).is_ok();
    println!("{{}}", if delegate {{ {:?} }} else {{ {:?} }});
}}"#,
        answer("@Argo: Confirme o resultado."),
        answer("Feito."),
    ))
}

struct Turns {
    scenario: Scenario,
    cli: FakeCli,
    linux: PathBuf,
}

impl Turns {
    fn new() -> Self {
        let scenario = scenario();
        let repo = scenario.repo.path.clone();
        let mut name = repo.file_name().expect("nome do repositório").to_os_string();
        name.push(WORKTREE_SUFFIX);
        let linux = repo.with_file_name(name);
        let _ = fs::remove_dir_all(&linux);
        git_in(&repo, &["worktree", "add", "-b", "feat/linux-build", linux.to_str().unwrap()]);
        let cli = cwd_recording_cli();
        use_fake_claude(&scenario.world.app, &cli.program);
        let handle = scenario.world.app.handle().clone();
        scenario.world.app.manage(crate::mcp::McpState::start(handle));
        Self { scenario, cli, linux }
    }

    fn send(&self, extra: Value) -> Result<Value, String> {
        let mut arguments = json!({ "projectId": self.scenario.project_id, "to": AGENT, "text": "Oi", "runId": NEXT_RUN.fetch_add(1, Ordering::SeqCst) });
        for (key, value) in extra.as_object().expect("objeto") {
            arguments[key] = value.clone();
        }
        self.scenario.call("send_request", arguments)
    }

    // As chamadas auxiliares (título, memória) abrem a CLI na pasta do processo e não são o turno.
    fn folders(&self) -> Vec<PathBuf> {
        let process = canonical(std::env::current_dir().expect("pasta do processo"));
        fs::read_to_string(self.cli.program.with_file_name(CWD_LOG))
            .unwrap_or_default()
            .lines()
            .map(canonical)
            .filter(|folder| *folder != process)
            .collect()
    }

    // Pastas abertas só por este pedido; espera a quantidade pedida, porque a delegação roda em segundo plano.
    fn folders_of(&self, extra: Value, expected: usize) -> Vec<PathBuf> {
        let before = self.folders().len();
        self.send(extra).expect("pedido aceito");
        let started = Instant::now();
        while self.folders().len() < before + expected && started.elapsed() < TURN_TIMEOUT {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(QUIET_PERIOD);
        self.folders().split_off(before)
    }
}

impl Drop for Turns {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.linux);
    }
}

fn canonical(path: impl AsRef<Path>) -> PathBuf {
    fs::canonicalize(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf())
}

#[test]
fn turno_roda_no_worktree_escolhido_e_a_conversa_o_mantem_ate_voltar_a_pasta_padrao() {
    let turns = Turns::new();
    let repo = canonical(&turns.scenario.repo.path);
    let linux = canonical(&turns.linux);
    let chosen = turns.linux.to_string_lossy().into_owned();

    assert_eq!(turns.folders_of(json!({}), 1), vec![repo.clone()]);
    assert_eq!(turns.folders_of(json!({ "worktreePath": chosen }), 1), vec![linux.clone()]);
    assert_eq!(turns.folders_of(json!({}), 1), vec![linux.clone()], "sem o argumento a escolha continua");
    let card = turns.scenario.create("Outra conversa", json!({ "mode": "local" })).expect("card");
    let in_card = json!({ "itemId": card["id"] });
    assert_eq!(turns.folders_of(in_card, 1), vec![repo.clone()], "outra conversa não herda");
    let chosen_in_card = json!({ "itemId": card["id"], "worktreePath": chosen });
    assert_eq!(turns.folders_of(chosen_in_card, 1), vec![linux.clone()], "o card também obedece a escolha");

    fs::write(turns.cli.program.with_file_name(DELEGATE_MARKER), "").unwrap();
    let delegated = turns.folders_of(json!({ "to": "ember" }), 2);
    assert!(delegated.len() >= 2, "a delegação deveria abrir outra CLI: {delegated:?}");
    assert!(delegated.iter().all(|folder| *folder == linux), "delegado fora do worktree: {delegated:?}");

    assert_eq!(turns.folders_of(json!({ "worktreePath": "" }), 1), vec![repo.clone()]);
    assert_eq!(turns.folders_of(json!({}), 1), vec![repo]);
}

#[test]
fn caminho_que_nao_e_worktree_e_recusado_e_worktree_apagado_volta_a_pasta_do_projeto() {
    let turns = Turns::new();
    let repo = canonical(&turns.scenario.repo.path);
    let chosen = turns.linux.to_string_lossy().into_owned();
    let elsewhere = turns.scenario.world.dir.to_string_lossy().into_owned();

    let refused = turns.send(json!({ "worktreePath": elsewhere })).expect_err("fora do projeto");
    assert!(refused.contains("worktree"), "{refused}");
    assert!(turns.folders().is_empty(), "nenhuma CLI deveria abrir");

    assert_eq!(turns.folders_of(json!({ "worktreePath": chosen }), 1), vec![canonical(&turns.linux)]);
    git_in(&turns.scenario.repo.path, &["worktree", "remove", "--force", &chosen]);
    assert_eq!(turns.folders_of(json!({}), 1), vec![repo]);
}

#[test]
fn pedido_enfileirado_guarda_o_worktree_escolhido() {
    let turns = Turns::new();
    let chosen = turns.linux.to_string_lossy().into_owned();

    turns
        .scenario
        .call(
            "enqueue_queued_request",
            json!({ "projectId": turns.scenario.project_id, "to": AGENT, "text": "Oi", "worktreePath": chosen }),
        )
        .expect("enfileirado");
    let listed = turns.scenario.call("list_queued_requests", json!({})).expect("fila");

    assert_eq!(listed[0]["worktreePath"], chosen);
}
