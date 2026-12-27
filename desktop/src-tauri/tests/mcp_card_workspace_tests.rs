use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world_with_default_llm as world, Caller, World};
use crate::db::NewProject;
use crate::projects::worktree::project_worktrees_dir;

static NEXT_REPO: AtomicU32 = AtomicU32::new(0);
static WORKTREES_LOCK: Mutex<()> = Mutex::new(());
pub(super) const MAIN_BRANCH: &str = "main";
pub(super) const SHARED_FILE: &str = "shared.txt";

pub(super) struct Repo {
    pub(super) path: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

// Cada teste tem banco próprio, então todos caem no projeto 1 e no card T1: a pasta de worktrees é a mesma.
// A trava serializa os cenários e cada um começa e termina com essa pasta vazia.
pub(super) struct Scenario {
    pub(super) world: World,
    pub(super) repo: Repo,
    pub(super) project_id: i64,
    pub(super) leader: Caller,
    _serial: MutexGuard<'static, ()>,
}

impl Drop for Scenario {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.worktrees_root());
    }
}

pub(super) fn git_in(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git instalado");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

pub(super) fn commit(dir: &Path, message: &str) {
    git_in(dir, &["add", "."]);
    git_in(
        dir,
        &[
            "-c",
            "user.name=Teste",
            "-c",
            "user.email=teste@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            message,
        ],
    );
}

pub(super) fn scenario() -> Scenario {
    let serial = WORKTREES_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let path = crate::test_dirs::temp_dir().join(format!(
        "vokia-card-workspace-{}-{}",
        std::process::id(),
        NEXT_REPO.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&path).expect("pasta do repositório");
    let repo = Repo { path };
    git_in(&repo.path, &["init", "-b", MAIN_BRANCH]);
    git_in(&repo.path, &["config", "core.autocrlf", "false"]);
    fs::write(repo.path.join(SHARED_FILE), "original\n").unwrap();
    commit(&repo.path, "base");
    let world = world();
    let project_id = world
        .db()
        .insert_project(&NewProject {
            name: "repo",
            symbol: "folder",
            description: "",
            path: &repo.path.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto criado")
        .id;
    let leader = world.leader(project_id);
    let scenario = Scenario {
        world,
        repo,
        project_id,
        leader,
        _serial: serial,
    };
    let _ = fs::remove_dir_all(scenario.worktrees_root());
    scenario
}

impl Scenario {
    pub(super) fn call(&self, name: &str, arguments: Value) -> Result<Value, String> {
        let outcome = self.world.command(&self.leader, name, arguments);
        if outcome.is_error {
            return Err(outcome.text);
        }
        Ok(serde_json::from_str(&outcome.text).unwrap_or(Value::Null))
    }

    pub(super) fn create(&self, title: &str, workspace: Value) -> Result<Value, String> {
        self.call(
            "create_backlog_item",
            json!({
                "projectId": self.project_id,
                "request": { "title": title, "origin": "usuario" },
                "workspace": workspace,
            }),
        )
    }

    pub(super) fn card_titles(&self) -> Vec<String> {
        let backlog = self
            .call("list_backlog", json!({ "projectId": self.project_id }))
            .expect("backlog");
        backlog["items"]
            .as_array()
            .expect("itens")
            .iter()
            .map(|item| item["title"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn worktrees_root(&self) -> PathBuf {
        let data_dir = self.world.app.path().app_data_dir().expect("pasta de dados");
        project_worktrees_dir(&data_dir, self.project_id)
    }
}

#[test]
fn card_nasce_com_worktree_na_branch_escolhida_levando_as_alteracoes_do_checkout() {
    let scenario = scenario();
    git_in(&scenario.repo.path, &["checkout", "-b", "feat/base"]);
    fs::write(scenario.repo.path.join(SHARED_FILE), "da base\n").unwrap();
    commit(&scenario.repo.path, "base da feature");
    fs::write(scenario.repo.path.join("rascunho.txt"), "rascunho\n").unwrap();

    let card = scenario
        .create(
            "Card com worktree e copia",
            json!({
                "mode": "worktree",
                "baseRef": "feat/base",
                "branch": "feat/card-copia",
                "copyFrom": { "includeChanges": true },
            }),
        )
        .expect("card criado");

    assert_eq!(card["workspaceMode"], "worktree");
    assert_eq!(card["branch"], "feat/card-copia");
    let path = PathBuf::from(card["worktreePath"].as_str().expect("worktree gravado"));
    assert!(path.starts_with(scenario.worktrees_root()), "{}", path.display());
    assert_eq!(fs::read_to_string(path.join(SHARED_FILE)).unwrap(), "da base\n");
    assert_eq!(fs::read_to_string(path.join("rascunho.txt")).unwrap(), "rascunho\n");
    assert_eq!(git_in(&path, &["branch", "--show-current"]), "feat/card-copia");
    let activity = card["activity"].to_string();
    assert!(activity.contains("feat/card-copia"), "{activity}");

    let options = scenario
        .call("card_workspace_options", json!({ "projectId": scenario.project_id }))
        .expect("opções");
    assert_eq!(options["isGitRepo"], true);
    assert_eq!(options["canBranch"], true);
    assert_eq!(options["currentBranch"], "feat/base");
    let worktrees = options["worktrees"].as_array().expect("worktrees");
    assert!(worktrees.iter().any(|entry| entry["isMain"] == true));
    let linked = worktrees
        .iter()
        .find(|entry| entry["branch"] == "feat/card-copia")
        .expect("worktree do card listado");
    assert_eq!(linked["itemId"], card["id"]);
}

#[test]
fn card_pode_partir_do_worktree_de_outro_card() {
    let scenario = scenario();
    let first = scenario
        .create("Primeiro card base", json!({ "mode": "worktree" }))
        .expect("primeiro card");
    let first_path = PathBuf::from(first["worktreePath"].as_str().unwrap());
    fs::write(first_path.join(SHARED_FILE), "trabalho do primeiro\n").unwrap();
    commit(&first_path, "trabalho");
    fs::write(first_path.join("pendente.txt"), "pendente\n").unwrap();

    let second = scenario
        .create(
            "Segundo card derivado",
            json!({
                "mode": "worktree",
                "copyFrom": { "itemId": first["id"], "includeChanges": true },
            }),
        )
        .expect("segundo card");
    let second_path = PathBuf::from(second["worktreePath"].as_str().unwrap());
    assert_eq!(
        git_in(&second_path, &["rev-parse", "HEAD"]),
        git_in(&first_path, &["rev-parse", "HEAD"])
    );
    assert_eq!(fs::read_to_string(second_path.join("pendente.txt")).unwrap(), "pendente\n");
}

#[test]
fn falha_no_ambiente_nao_deixa_card_nem_branch_pela_metade() {
    let scenario = scenario();
    let error = scenario
        .create(
            "Card com base inexistente",
            json!({ "mode": "worktree", "baseRef": "nao-existe", "branch": "feat/orfa" }),
        )
        .expect_err("deveria falhar");
    assert!(error.contains("nao-existe"), "{error}");
    assert!(scenario.card_titles().is_empty());
    assert!(!git_in(&scenario.repo.path, &["branch"]).contains("feat/orfa"));

    let invalid = scenario
        .create("Card auto com branch", json!({ "mode": "auto", "branch": "feat/x" }))
        .expect_err("opções de worktree sem modo worktree");
    assert!(!invalid.is_empty());
    let existing_without_name = scenario
        .create("Card existente sem nome", json!({ "mode": "worktree", "useExistingBranch": true }))
        .expect_err("branch existente exige nome");
    assert!(!existing_without_name.is_empty());
    assert!(scenario.card_titles().is_empty());

    let copy_without_worktree = scenario
        .create(
            "Card copiando card sem worktree",
            json!({ "mode": "worktree", "copyFrom": { "itemId": "nao-existe" } }),
        )
        .expect_err("card de origem inexistente");
    assert!(!copy_without_worktree.is_empty());
    assert!(scenario.card_titles().is_empty());
}

#[test]
fn modo_local_e_auto_so_gravam_a_escolha_e_o_modo_pode_mudar_depois() {
    let scenario = scenario();
    let local = scenario
        .create("Card local", json!({ "mode": "local" }))
        .expect("card local");
    assert_eq!(local["workspaceMode"], "local");
    assert!(local["worktreePath"].is_null());

    let plain = scenario
        .call(
            "create_backlog_item",
            json!({ "projectId": scenario.project_id, "request": { "title": "Card sem ambiente", "origin": "usuario" } }),
        )
        .expect("contrato antigo, sem workspace, continua valendo");
    assert!(plain.get("workspaceMode").is_none());

    scenario
        .call(
            "set_item_workspace_mode",
            json!({ "projectId": scenario.project_id, "itemId": plain["id"], "mode": "worktree" }),
        )
        .expect("modo alterado");
    scenario
        .call(
            "set_item_workspace_mode",
            json!({ "projectId": scenario.project_id, "itemId": local["id"], "mode": "auto" }),
        )
        .expect("modo voltou ao automático");
    let backlog = scenario
        .call("list_backlog", json!({ "projectId": scenario.project_id }))
        .expect("backlog");
    let mode_of = |id: &Value| {
        backlog["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| &item["id"] == id)
            .map(|item| item.get("workspaceMode").cloned().unwrap_or(Value::Null))
            .unwrap()
    };
    assert_eq!(mode_of(&plain["id"]), "worktree");
    assert_eq!(mode_of(&local["id"]), Value::Null);

    let wrong_mode = scenario.call(
        "set_item_workspace_mode",
        json!({ "projectId": scenario.project_id, "itemId": local["id"], "mode": "sempre" }),
    );
    assert!(wrong_mode.expect_err("modo inválido").contains("sempre"));
}

#[test]
fn issue_entra_como_vinculo_e_referencia_invalida_volta_erro_antes_de_chamar_o_gh() {
    let scenario = scenario();
    let card = scenario
        .call(
            "create_backlog_item",
            json!({
                "projectId": scenario.project_id,
                "request": {
                    "title": "Corrigir login",
                    "origin": "usuario",
                    "links": [{ "id": "issue:12", "label": "#12 Corrigir login", "kind": "issue", "url": "https://github.com/acme/app/issues/12" }],
                },
            }),
        )
        .expect("card criado a partir da issue");
    assert_eq!(card["links"][0]["kind"], "issue");
    assert_eq!(card["links"][0]["url"], "https://github.com/acme/app/issues/12");

    let linked = scenario
        .call(
            "link_git_ref",
            json!({ "projectId": scenario.project_id, "itemId": card["id"], "kind": "issue", "refId": "13" }),
        )
        .expect("issue vinculada");
    assert_eq!(linked["id"], "issue:13");

    let invalid = scenario
        .call(
            "fetch_github_item",
            json!({ "projectId": scenario.project_id, "reference": "nao-e-issue" }),
        )
        .expect_err("referência inválida");
    assert!(invalid.contains("nao-e-issue"), "{invalid}");
    let wrong_kind = scenario
        .call(
            "list_github_items",
            json!({ "projectId": scenario.project_id, "kind": "discussion" }),
        )
        .expect_err("tipo inválido");
    assert!(wrong_kind.contains("discussion"), "{wrong_kind}");
}

#[test]
fn projeto_sem_git_informa_que_nao_ha_worktree_e_recusa_o_modo_worktree() {
    let scenario = scenario();
    fs::remove_dir_all(scenario.repo.path.join(".git")).unwrap();
    let options = scenario
        .call("card_workspace_options", json!({ "projectId": scenario.project_id }))
        .expect("opções");
    assert_eq!(options["isGitRepo"], false);
    assert_eq!(options["branches"], json!([]));
    let error = scenario
        .create("Card sem git", json!({ "mode": "worktree" }))
        .expect_err("sem git não há worktree");
    assert!(!error.is_empty());
    assert!(scenario.card_titles().is_empty());
}

#[test]
fn novos_comandos_aparecem_no_catalogo_de_commands_list() {
    let scenario = scenario();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/list", "params": { "domain": "backlog" } });
    let reply = super::support::run(super::support::send(
        scenario.world.port,
        &super::support::Request::post(scenario.world.port, &scenario.leader.token, body),
    ));
    let listed = reply.json()["result"]["commands"].to_string();
    for name in [
        "card_workspace_options",
        "create_project_worktree",
        "list_github_items",
        "fetch_github_item",
        "set_item_workspace_mode",
    ] {
        assert!(listed.contains(name), "{name} ausente em commands/list");
    }
}

#[test]
fn create_project_worktree_cria_worktree_isolado_a_partir_de_ref_base_e_aparece_nas_opcoes() {
    let scenario = scenario();
    let created = scenario
        .call(
            "create_project_worktree",
            json!({
                "projectId": scenario.project_id,
                "baseRef": "main",
                "branch": "feat/thread-isolada"
            }),
        )
        .expect("worktree criado");
    let wt_path = created["path"].as_str().expect("path");
    assert_eq!(created["branch"], "feat/thread-isolada");
    assert_eq!(created["baseRef"], "main");
    assert!(std::path::Path::new(wt_path).is_dir(), "pasta do worktree deve existir: {wt_path}");

    let options = scenario
        .call("card_workspace_options", json!({ "projectId": scenario.project_id }))
        .expect("opções atualizadas");
    let worktrees = options["worktrees"].as_array().expect("worktrees");
    assert!(
        worktrees.iter().any(|wt| wt["branch"] == "feat/thread-isolada"),
        "worktree recém-criado deve aparecer nas opções: {options}"
    );
}
