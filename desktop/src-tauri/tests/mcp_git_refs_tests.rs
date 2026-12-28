// O seletor de branch/worktree lê `card_workspace_options`: o retorno tem de acompanhar o git mexido por fora do app.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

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
