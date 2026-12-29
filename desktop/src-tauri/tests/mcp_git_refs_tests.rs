// O seletor de branch/worktree lê `card_workspace_options`: o retorno tem de acompanhar o git mexido por fora do app.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tauri::Manager;

use crate::projects::worktree::{project_worktrees_dir, sweep_dead_worktrees};

use super::card_workspace_tests::{commit, git_in, scenario, Scenario, MAIN_BRANCH};

const BRANCHES_ABOVE_LIST_CAP: usize = 205;

struct Outside {
    path: PathBuf,
}

impl Outside {
    fn beside(repo: &Path, suffix: &str) -> Self {
        let mut name = repo.file_name().expect("nome do repositório").to_os_string();
        name.push(suffix);
        Self { path: repo.with_file_name(name) }
    }

    fn arg(&self) -> &str {
        self.path.to_str().expect("caminho utf-8")
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn options(scenario: &Scenario) -> Value {
    scenario
        .call("card_workspace_options", json!({ "projectId": scenario.project_id }))
        .expect("opções")
}

fn worktrees(options: &Value) -> Vec<Value> {
    options["worktrees"].as_array().expect("worktrees").clone()
}

fn entry_of<'a>(entries: &'a [Value], folder: &Path) -> Option<&'a Value> {
    let name = folder.file_name().and_then(|name| name.to_str()).expect("nome da pasta");
    entries
        .iter()
        .find(|entry| entry["path"].as_str().is_some_and(|path| path.ends_with(&format!("/{name}"))))
}

#[test]
fn worktree_criado_fora_do_app_aparece_com_a_branch_e_acompanha_renomear_mover_e_remover() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    assert_eq!(worktrees(&options(&scenario)).len(), 1);

    let linux = Outside::beside(&repo, "-wt-linux");
    git_in(&repo, &["worktree", "add", "-b", "feat/linux-build", linux.arg()]);
    let after_add = options(&scenario);
    let listed = worktrees(&after_add);
    let added = entry_of(&listed, &linux.path).expect("worktree novo listado");
    assert_eq!(added["branch"], "feat/linux-build");
    assert_eq!(added["current"], false);
    assert!(after_add["branches"].to_string().contains("feat/linux-build"));
    assert_eq!(after_add["currentBranch"], MAIN_BRANCH);

    git_in(&linux.path, &["branch", "-m", "feat/linux-renamed"]);
    let renamed = options(&scenario);
    assert_eq!(entry_of(&worktrees(&renamed), &linux.path).expect("renomeada")["branch"], "feat/linux-renamed");
    assert!(!renamed["branches"].to_string().contains("feat/linux-build"));

    let moved = Outside::beside(&repo, "-wt-moved");
    git_in(&repo, &["worktree", "move", linux.arg(), moved.arg()]);
    let after_move = worktrees(&options(&scenario));
    assert!(entry_of(&after_move, &linux.path).is_none());
    assert_eq!(entry_of(&after_move, &moved.path).expect("movido")["branch"], "feat/linux-renamed");

    git_in(&repo, &["worktree", "remove", moved.arg()]);
    git_in(&repo, &["branch", "-D", "feat/linux-renamed"]);
    let removed = options(&scenario);
    assert_eq!(worktrees(&removed).len(), 1);
    assert!(!removed["branches"].to_string().contains("feat/linux-renamed"));
}

#[test]
fn worktree_com_pasta_apagada_sem_prune_nao_e_listado_mesmo_travado() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    let apagado = Outside::beside(&repo, "-wt-apagado");
    let travado = Outside::beside(&repo, "-wt-travado");
    git_in(&repo, &["worktree", "add", "-b", "feat/apagado", apagado.arg()]);
    git_in(&repo, &["worktree", "add", "-b", "feat/travado", travado.arg()]);
    git_in(&repo, &["worktree", "lock", travado.arg()]);
    fs::remove_dir_all(&apagado.path).unwrap();
    fs::remove_dir_all(&travado.path).unwrap();

    let listed = worktrees(&options(&scenario));

    assert_eq!(listed.len(), 1, "{listed:?}");
}

#[test]
fn head_destacado_no_checkout_do_projeto_fica_sem_branch_atual_e_marcado_como_atual() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    git_in(&repo, &["checkout", "--detach"]);
    let head = git_in(&repo, &["rev-parse", "HEAD"]);

    let detached = options(&scenario);

    assert_eq!(detached["currentBranch"], Value::Null);
    let listed = worktrees(&detached);
    let current = listed.iter().find(|entry| entry["current"] == true).expect("checkout atual");
    assert_eq!(current["branch"], Value::Null);
    assert_eq!(current["head"], head);
    // O seletor oferece o commit curto como base quando não há branch.
    let created = scenario
        .call(
            "create_project_worktree",
            json!({ "projectId": scenario.project_id, "baseRef": &head[..7], "branch": "feat/do-commit" }),
        )
        .expect("worktree a partir do commit");
    assert_eq!(created["branch"], "feat/do-commit");
}

#[test]
fn projeto_apontando_para_um_worktree_marca_ele_como_atual_e_lista_o_checkout_principal() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    let linked = Outside::beside(&repo, "-wt-projeto");
    git_in(&repo, &["worktree", "add", "-b", "feat/projeto", linked.arg()]);
    scenario
        .world
        .db()
        .conn()
        .expect("conexão")
        .execute("UPDATE projects SET path = ?1 WHERE id = ?2", (linked.arg(), scenario.project_id))
        .expect("caminho do projeto");

    let from_linked = options(&scenario);

    assert_eq!(from_linked["currentBranch"], "feat/projeto");
    let listed = worktrees(&from_linked);
    assert_eq!(entry_of(&listed, &linked.path).expect("o próprio")["current"], true);
    let main = entry_of(&listed, &repo).expect("checkout principal");
    assert_eq!((main["isMain"].clone(), main["current"].clone()), (json!(true), json!(false)));
}

#[test]
fn branch_atual_antiga_continua_conhecida_quando_a_lista_de_branches_passa_do_teto() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    git_in(&repo, &["checkout", "-b", "bulk"]);
    fs::write(repo.join("novo.txt"), "novo\n").unwrap();
    commit(&repo, "mais novo que a main");
    let head = git_in(&repo, &["rev-parse", "HEAD"]);
    let mut update = Command::new("git")
        .args(["update-ref", "--stdin"])
        .current_dir(&repo)
        .stdin(Stdio::piped())
        .spawn()
        .expect("git instalado");
    let mut stdin = update.stdin.take().expect("stdin");
    for index in 0..BRANCHES_ABOVE_LIST_CAP {
        writeln!(stdin, "create refs/heads/bulk-{index:03} {head}").unwrap();
    }
    drop(stdin);
    assert!(update.wait().expect("update-ref").success());
    git_in(&repo, &["checkout", MAIN_BRANCH]);

    assert_eq!(options(&scenario)["currentBranch"], MAIN_BRANCH);
}

fn open_branch(scenario: &Scenario, branch: &str) -> Result<Value, String> {
    scenario.call(
        "create_project_worktree",
        json!({ "projectId": scenario.project_id, "branch": branch, "useExistingBranch": true }),
    )
}

fn folder_of(created: &Value) -> PathBuf {
    PathBuf::from(created["path"].as_str().expect("caminho"))
}

#[test]
fn escolher_branch_sem_worktree_abre_um_nela_sem_criar_outra_branch() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    git_in(&repo, &["branch", "feat/pronta"]);

    let created = open_branch(&scenario, "feat/pronta").expect("worktree da branch local");

    assert_eq!(created["branch"], "feat/pronta");
    assert_eq!(git_in(&folder_of(&created), &["branch", "--show-current"]), "feat/pronta");
    assert!(!git_in(&repo, &["branch", "--list"]).contains("vokia/"));
    assert!(open_branch(&scenario, "feat/pronta").is_err(), "a branch já tem worktree");
}

#[test]
fn branch_remota_ganha_uma_local_que_a_rastreia_mesmo_com_pasta_homonima_sobrando() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    git_in(&repo, &["update-ref", "refs/remotes/origin/feat/remota", "HEAD"]);
    git_in(&repo, &["config", "remote.origin.url", repo.to_str().unwrap()]);
    git_in(&repo, &["config", "remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"]);
    let data_dir = scenario.world.app.path().app_data_dir().expect("pasta de dados");
    let leftover = project_worktrees_dir(&data_dir, scenario.project_id).join("origin-feat-remota");
    fs::create_dir_all(&leftover).unwrap();

    let created = open_branch(&scenario, "origin/feat/remota").expect("worktree da branch remota");

    assert_eq!(created["branch"], "feat/remota");
    let folder = folder_of(&created);
    assert!(folder.ends_with("origin-feat-remota-2"), "{folder:?}");
    assert_eq!(git_in(&folder, &["rev-parse", "--abbrev-ref", "@{upstream}"]), "origin/feat/remota");
}

#[test]
fn varredura_de_worktrees_mortos_poupa_os_que_o_usuario_abriu() {
    let scenario = scenario();
    let repo = scenario.repo.path.clone();
    git_in(&repo, &["branch", "feat/parada"]);
    let chosen = folder_of(&open_branch(&scenario, "feat/parada").expect("worktree escolhido"));
    let fresh = scenario
        .call("create_project_worktree", json!({ "projectId": scenario.project_id }))
        .expect("novo worktree");
    let data_dir = scenario.world.app.path().app_data_dir().expect("pasta de dados");
    let root = project_worktrees_dir(&data_dir, scenario.project_id);
    let orphan = root.join("card-apagado");
    git_in(&repo, &["worktree", "add", "-b", "vokia/card-apagado", orphan.to_str().unwrap()]);

    let removed = tauri::async_runtime::block_on(sweep_dead_worktrees(&repo, &root, &Default::default()))
        .expect("varredura");

    assert_eq!(removed, vec!["card-apagado".to_string()]);
    assert!(chosen.is_dir() && folder_of(&fresh).is_dir());
}
