use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use std::collections::HashSet;
use super::copy::{WORKTREE_INCLUDE_FILE, worktree_include_entries};
use super::create::{CopySource, WorktreeRequest, create_with_options};
use super::error::WorktreeError;
use super::git::{can_branch, is_git_repo};
use super::lifecycle::{CleanupOutcome, KeepReason, RemoveOutcome, Worktree, ensure, remove, sweep_dead_worktrees};
use super::listing::{list_branches, list_worktrees};
use super::setup_env::{WorktreeAccelerate, cargo_target_env};

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);
const MAIN_BRANCH: &str = "main";
const SHARED_FILE: &str = "shared.txt";
const ORIGINAL: &str = "original\n";

struct Sandbox {
    root: PathBuf,
    project: PathBuf,
    worktrees: PathBuf,
}

impl Sandbox {
    fn new() -> Sandbox {
        let root = crate::test_dirs::temp_dir().join(format!(
            "vokia-worktree-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        let project = root.join("projeto");
        fs::create_dir_all(&project).expect("pasta do projeto");
        Sandbox {
            worktrees: root.join("worktrees"),
            project,
            root,
        }
    }

    fn with_repo() -> Sandbox {
        let sandbox = Sandbox::new();
        git_in(&sandbox.project, &["init", "-b", MAIN_BRANCH]);
        git_in(&sandbox.project, &["config", "core.autocrlf", "false"]);
        fs::write(sandbox.project.join(SHARED_FILE), ORIGINAL).expect("arquivo base");
        git_in(&sandbox.project, &["add", "."]);
        commit(&sandbox.project, "base");
        sandbox
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn git_in(dir: &Path, args: &[&str]) -> String {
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

fn commit(dir: &Path, message: &str) {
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

fn create_item(sandbox: &Sandbox, item: &str) -> Result<Worktree, WorktreeError> {
    create_request(sandbox, item, &WorktreeRequest::default())
}

fn ensure_item(sandbox: &Sandbox, item: &str) -> Result<Worktree, WorktreeError> {
    tauri::async_runtime::block_on(ensure(&sandbox.project, &sandbox.worktrees, item, None))
}

fn remove_item(sandbox: &Sandbox, worktree: &Worktree) -> Result<RemoveOutcome, WorktreeError> {
    tauri::async_runtime::block_on(remove(
        &sandbox.project,
        &worktree.path,
        &worktree.branch,
        MAIN_BRANCH,
    ))
}

fn branches(sandbox: &Sandbox) -> Vec<String> {
    git_in(&sandbox.project, &["branch", "--format=%(refname:short)"])
        .lines()
        .map(str::to_string)
        .collect()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("arquivo legível")
}

#[test]
fn criar_gera_branch_e_pasta_do_item_sem_tocar_na_pasta_principal() {
    let sandbox = Sandbox::with_repo();

    let worktree = create_item(&sandbox, "card-1").expect("worktree");

    assert_eq!(worktree.branch, "vokia/card-1");
    assert_eq!(worktree.path, sandbox.worktrees.join("card-1"));
    assert_eq!(
        git_in(&worktree.path, &["branch", "--show-current"]),
        "vokia/card-1"
    );
    assert_eq!(read(&worktree.path.join(SHARED_FILE)), ORIGINAL);
    assert_eq!(
        git_in(&sandbox.project, &["branch", "--show-current"]),
        MAIN_BRANCH
    );
    assert_eq!(git_in(&sandbox.project, &["status", "--porcelain"]), "");
}

#[test]
fn id_com_caracteres_fora_do_permitido_vira_nome_seguro_de_branch_e_pasta() {
    let sandbox = Sandbox::with_repo();

    let worktree = create_item(&sandbox, "feat/login x:y").expect("worktree");

    assert_eq!(worktree.branch, "vokia/feat-login-x-y");
    assert_eq!(worktree.path, sandbox.worktrees.join("feat-login-x-y"));
    assert!(worktree.path.is_dir());
}

#[test]
fn mesmo_id_duas_vezes_e_conflito_e_a_primeira_pasta_continua_intacta() {
    let sandbox = Sandbox::with_repo();
    let first = create_item(&sandbox, "card-1").expect("worktree");

    let second = create_item(&sandbox, "card-1");

    assert!(
        matches!(&second, Err(WorktreeError::NameConflict(name)) if name == "card-1"),
        "{:?}", second.as_ref().err()
    );
    assert!(first.path.is_dir());
}

#[test]
fn ids_que_viram_o_mesmo_nome_seguro_conflitam_em_vez_de_dividir_a_pasta() {
    let sandbox = Sandbox::with_repo();
    create_item(&sandbox, "a/b").expect("worktree");

    let second = create_item(&sandbox, "a b");

    assert!(
        matches!(second, Err(WorktreeError::NameConflict(_))),
        "{:?}", second.as_ref().err()
    );
}

#[test]
fn branch_ja_existente_com_o_nome_do_item_e_conflito_e_nada_e_criado() {
    let sandbox = Sandbox::with_repo();
    git_in(&sandbox.project, &["branch", "vokia/card-9"]);

    let result = create_item(&sandbox, "card-9");

    assert!(
        matches!(result, Err(WorktreeError::NameConflict(_))),
        "{:?}", result.as_ref().err()
    );
    assert!(!sandbox.worktrees.join("card-9").exists());
}

#[test]
fn caminho_acima_do_limite_e_recusado_antes_de_criar() {
    let sandbox = Sandbox::with_repo();
    let long_id = "x".repeat(300);

    let result = create_item(&sandbox, &long_id);

    assert!(
        matches!(result, Err(WorktreeError::PathTooLong(_))),
        "{:?}", result.as_ref().err()
    );
    assert!(!sandbox.worktrees.exists());
}

#[test]
fn repositorio_sem_commits_nao_tem_base_para_worktree() {
    let sandbox = Sandbox::new();
    git_in(&sandbox.project, &["init", "-b", MAIN_BRANCH]);

    assert!(!tauri::async_runtime::block_on(can_branch(&sandbox.project)));
}

#[test]
fn repositorio_com_commit_tem_base_para_worktree() {
    let sandbox = Sandbox::with_repo();

    assert!(tauri::async_runtime::block_on(can_branch(&sandbox.project)));
}

#[test]
fn pasta_sem_git_nao_tem_base_para_worktree() {
    let sandbox = Sandbox::new();

    assert!(!tauri::async_runtime::block_on(can_branch(&sandbox.project)));
}

#[test]
fn projeto_sem_git_e_recusado_sem_criar_pasta_de_worktrees() {
    let sandbox = Sandbox::new();

    let result = create_item(&sandbox, "card-1");

    assert!(matches!(result, Err(WorktreeError::Git(_))), "{:?}", result.as_ref().err());
    assert!(!sandbox.worktrees.exists());
}

#[test]
fn ensure_reaproveita_a_pasta_do_mesmo_item_sem_recriar() {
    let sandbox = Sandbox::with_repo();
    let first = ensure_item(&sandbox, "card-1").expect("primeira");
    fs::write(first.path.join("trabalho.txt"), "em andamento").unwrap();

    let second = ensure_item(&sandbox, "card-1").expect("segunda");

    assert_eq!(second.path, first.path);
    assert_eq!(second.branch, "vokia/card-1");
    assert!(second.path.join("trabalho.txt").is_file());
}

#[test]
fn remover_worktree_limpo_e_sem_commits_apaga_pasta_e_branch() {
    let sandbox = Sandbox::with_repo();
    let worktree = create_item(&sandbox, "card-1").expect("worktree");

    let outcome = remove_item(&sandbox, &worktree).expect("remoção");

    assert!(matches!(outcome, RemoveOutcome::Removed));
    assert!(!worktree.path.exists());
    assert_eq!(branches(&sandbox), vec![MAIN_BRANCH.to_string()]);
}

#[test]
fn remover_worktree_com_commit_guarda_a_branch_e_conta_os_commits() {
    let sandbox = Sandbox::with_repo();
    let worktree = create_item(&sandbox, "card-1").expect("worktree");
    fs::write(worktree.path.join("novo.txt"), "feito").unwrap();
    git_in(&worktree.path, &["add", "."]);
    commit(&worktree.path, "trabalho do item");

    let outcome = remove_item(&sandbox, &worktree).expect("remoção");

    assert!(
        matches!(outcome, RemoveOutcome::BranchKept { commits: 1 })
    );
    // Commit fora da base: pasta e branch ficam como estão, para o trabalho não se perder.
    assert!(worktree.path.exists());
    assert!(branches(&sandbox).contains(&"vokia/card-1".to_string()));
}

fn cleanup_done(sandbox: &Sandbox, item: &str) -> Result<CleanupOutcome, WorktreeError> {
    tauri::async_runtime::block_on(super::lifecycle::cleanup_done(&sandbox.project, &sandbox.worktrees, item))
}

#[test]
fn concluir_card_integrado_e_limpo_remove_pasta_e_branch() {
    let sandbox = Sandbox::with_repo();
    let worktree = create_item(&sandbox, "card-1").expect("worktree");

    let outcome = cleanup_done(&sandbox, "card-1").expect("limpeza");

    assert_eq!(outcome, CleanupOutcome::Removed);
    assert!(!worktree.path.exists());
    assert_eq!(branches(&sandbox), vec![MAIN_BRANCH.to_string()]);
}

#[test]
fn concluir_card_com_commit_fora_da_main_mantem_pasta_e_branch_com_o_motivo() {
    let sandbox = Sandbox::with_repo();
    let worktree = create_item(&sandbox, "card-2").expect("worktree");
    fs::write(worktree.path.join("novo.txt"), "feito").unwrap();
    git_in(&worktree.path, &["add", "."]);
    commit(&worktree.path, "trabalho do item");

    let outcome = cleanup_done(&sandbox, "card-2").expect("limpeza");

    assert!(
        matches!(&outcome, CleanupOutcome::Kept(KeepReason::UnmergedCommits { commits: 1, .. })),
        "{outcome:?}"
    );
    assert!(worktree.path.exists());
    assert!(branches(&sandbox).contains(&"vokia/card-2".to_string()));
}

#[test]
fn concluir_card_com_alteracao_nao_commitada_mantem_tudo() {
    let sandbox = Sandbox::with_repo();
    let worktree = create_item(&sandbox, "card-3").expect("worktree");
    fs::write(worktree.path.join(SHARED_FILE), "editado\n").unwrap();

    let outcome = cleanup_done(&sandbox, "card-3").expect("limpeza");

    assert_eq!(
        outcome,
        CleanupOutcome::Kept(KeepReason::UncommittedChanges)
    );
    assert_eq!(read(&worktree.path.join(SHARED_FILE)), "editado\n");
    assert!(branches(&sandbox).contains(&"vokia/card-3".to_string()));
}

#[test]
fn concluir_card_sem_worktree_nem_branch_nao_faz_nada() {
    let sandbox = Sandbox::with_repo();

    let outcome = cleanup_done(&sandbox, "sem-worktree").expect("limpeza");

    assert_eq!(outcome, CleanupOutcome::Absent);
    assert_eq!(branches(&sandbox), vec![MAIN_BRANCH.to_string()]);
}

#[test]
fn remover_worktree_com_alteracao_nao_commitada_e_recusado_e_nada_se_perde() {
    let sandbox = Sandbox::with_repo();
    let worktree = create_item(&sandbox, "card-1").expect("worktree");
    fs::write(worktree.path.join(SHARED_FILE), "editado\n").unwrap();

    let outcome = remove_item(&sandbox, &worktree);

    assert!(
        matches!(outcome, Err(WorktreeError::UncommittedChanges(_))),
        "{:?}", outcome.as_ref().err()
    );
    assert_eq!(read(&worktree.path.join(SHARED_FILE)), "editado\n");
}

#[test]
fn dois_worktrees_editam_o_mesmo_arquivo_sem_interferir_um_no_outro_nem_na_principal() {
    let sandbox = Sandbox::with_repo();
    let first = create_item(&sandbox, "card-1").expect("primeiro");
    let second = create_item(&sandbox, "card-2").expect("segundo");

    fs::write(first.path.join(SHARED_FILE), "do card 1\n").unwrap();
    fs::write(second.path.join(SHARED_FILE), "do card 2\n").unwrap();

    assert_eq!(read(&first.path.join(SHARED_FILE)), "do card 1\n");
    assert_eq!(read(&second.path.join(SHARED_FILE)), "do card 2\n");
    assert_eq!(read(&sandbox.project.join(SHARED_FILE)), ORIGINAL);
    assert_eq!(git_in(&sandbox.project, &["status", "--porcelain"]), "");
}

const SETUP_MARK: &str = "preparo.txt";
const SETUP_OK: &str = "echo ok> preparo.txt";
const SETUP_FAILS: &str = "exit 1";

fn ensure_with_setup(sandbox: &Sandbox, item: &str, setup: &str) -> Result<Worktree, WorktreeError> {
    tauri::async_runtime::block_on(ensure(&sandbox.project, &sandbox.worktrees, item, Some(setup)))
}

#[test]
fn preparo_roda_dentro_do_worktree_e_nao_na_pasta_principal() {
    let sandbox = Sandbox::with_repo();

    let worktree = ensure_with_setup(&sandbox, "card-1", SETUP_OK).expect("worktree preparado");

    assert!(worktree.path.join(SETUP_MARK).exists());
    assert!(!sandbox.project.join(SETUP_MARK).exists());
}

#[test]
fn preparo_que_falha_desfaz_o_worktree_e_o_proximo_pedido_prepara_de_novo() {
    let sandbox = Sandbox::with_repo();

    let failed = ensure_with_setup(&sandbox, "card-1", SETUP_FAILS);

    assert!(matches!(failed, Err(WorktreeError::SetupFailed { .. })));
    assert!(!sandbox.worktrees.join("card-1").exists(), "pasta sem preparo não pode ser reaproveitada");
    assert!(!branches(&sandbox).contains(&"vokia/card-1".to_string()));

    let worktree = ensure_with_setup(&sandbox, "card-1", SETUP_OK).expect("segunda tentativa prepara");
    assert!(worktree.path.join(SETUP_MARK).exists());
}

#[test]
fn pasta_comum_sem_git_nao_e_repositorio_e_limpeza_nao_falha() {
    let sandbox = Sandbox::new();

    let rt = tokio::runtime::Runtime::new().unwrap();
    let is_repo = rt.block_on(is_git_repo(&sandbox.project));
    assert!(!is_repo, "pasta comum sem .git não deve ser tratada como repo git");

    let cleanup = rt
        .block_on(super::cleanup_done(&sandbox.project, &sandbox.worktrees, "T1"))
        .expect("cleanup_done em pasta comum não deve falhar");
    assert_eq!(cleanup, CleanupOutcome::Absent);

    let swept = rt
        .block_on(sweep_dead_worktrees(&sandbox.project, &sandbox.worktrees, &HashSet::new()))
        .expect("sweep_dead_worktrees em pasta comum não deve falhar");
    assert!(swept.is_empty());
}

fn create_request(
    sandbox: &Sandbox,
    item: &str,
    request: &WorktreeRequest,
) -> Result<Worktree, WorktreeError> {
    tauri::async_runtime::block_on(create_with_options(
        &sandbox.project,
        &sandbox.worktrees,
        item,
        request,
        None,
        &WorktreeAccelerate::default(),
    ))
}

fn head_of(dir: &Path, reference: &str) -> String {
    git_in(dir, &["rev-parse", reference])
}

fn branch_with_commit(sandbox: &Sandbox, branch: &str, content: &str) -> String {
    git_in(&sandbox.project, &["checkout", "-b", branch]);
    fs::write(sandbox.project.join(SHARED_FILE), content).expect("conteúdo da branch");
    git_in(&sandbox.project, &["add", "."]);
    commit(&sandbox.project, branch);
    let sha = head_of(&sandbox.project, "HEAD");
    git_in(&sandbox.project, &["checkout", MAIN_BRANCH]);
    sha
}

fn with_origin(sandbox: &Sandbox) -> PathBuf {
    let origin = sandbox.root.join("origin.git");
    git_in(&sandbox.root, &["init", "--bare", "-b", MAIN_BRANCH, "origin.git"]);
    let origin_arg = origin.to_string_lossy().into_owned();
    git_in(&sandbox.project, &["remote", "add", "origin", &origin_arg]);
    git_in(&sandbox.project, &["push", "origin", MAIN_BRANCH]);
    origin
}

#[test]
fn base_escolhida_e_branch_propria_criam_o_worktree_naquele_commit() {
    let sandbox = Sandbox::with_repo();
    let base = branch_with_commit(&sandbox, "feat/base", "da base\n");
    let request = WorktreeRequest {
        branch: Some("feat/card".to_string()),
        base_ref: Some("feat/base".to_string()),
        ..WorktreeRequest::default()
    };
    let worktree = create_request(&sandbox, "card", &request).expect("worktree criado");
    assert_eq!(worktree.branch, "feat/card");
    assert_eq!(head_of(&worktree.path, "HEAD"), base);
    assert_eq!(read(&sandbox.project.join(SHARED_FILE)), ORIGINAL);
}

#[test]
fn base_inexistente_e_recusada_sem_criar_pasta_nem_branch() {
    let sandbox = Sandbox::with_repo();
    let request = WorktreeRequest {
        base_ref: Some("nao-existe".to_string()),
        ..WorktreeRequest::default()
    };
    let error = create_request(&sandbox, "card", &request).err().expect("deveria falhar");
    assert!(matches!(error, WorktreeError::RefNotFound(ref name) if name == "nao-existe"), "{error:?}");
    assert!(!sandbox.worktrees.join("card").exists());
    assert_eq!(branches(&sandbox), vec![MAIN_BRANCH.to_string()]);
}

#[test]
fn base_com_cara_de_opcao_do_git_e_recusada() {
    let sandbox = Sandbox::with_repo();
    let request = WorktreeRequest {
        base_ref: Some("--orphan".to_string()),
        ..WorktreeRequest::default()
    };
    let error = create_request(&sandbox, "card", &request).err().expect("deveria falhar");
    assert!(matches!(error, WorktreeError::RefNotFound(_)), "{error:?}");
}

#[test]
fn branch_propria_que_ja_existe_e_recusada_e_nada_e_criado() {
    let sandbox = Sandbox::with_repo();
    branch_with_commit(&sandbox, "feat/ocupada", "x\n");
    let request = WorktreeRequest {
        branch: Some("feat/ocupada".to_string()),
        ..WorktreeRequest::default()
    };
    let error = create_request(&sandbox, "card", &request).err().expect("deveria falhar");
    assert!(matches!(error, WorktreeError::BranchExists(ref name) if name == "feat/ocupada"), "{error:?}");
    assert!(!sandbox.worktrees.join("card").exists());
}

#[test]
fn nome_de_branch_invalido_no_git_e_recusado() {
    let sandbox = Sandbox::with_repo();
    for invalid in ["com espaço", "-opcao", "a..b", "fim.lock"] {
        let request = WorktreeRequest {
            branch: Some(invalid.to_string()),
            ..WorktreeRequest::default()
        };
        let error = create_request(&sandbox, "card", &request).err().expect("deveria falhar");
        assert!(matches!(error, WorktreeError::InvalidBranch(_)), "{invalid}: {error:?}");
    }
    assert!(!sandbox.worktrees.exists());
}

#[test]
fn branch_existente_e_checada_no_worktree_e_a_limpeza_nao_a_apaga() {
    let sandbox = Sandbox::with_repo();
    let sha = branch_with_commit(&sandbox, "feat/existente", "existente\n");
    git_in(&sandbox.project, &["merge", "--ff-only", "feat/existente"]);
    let request = WorktreeRequest {
        branch: Some("feat/existente".to_string()),
        existing_branch: true,
        ..WorktreeRequest::default()
    };
    let worktree = create_request(&sandbox, "card", &request).expect("worktree criado");
    assert_eq!(worktree.branch, "feat/existente");
    assert_eq!(head_of(&worktree.path, "HEAD"), sha);
    assert_eq!(cleanup_done(&sandbox, "card").expect("limpeza"), CleanupOutcome::Removed);
    assert!(!worktree.path.exists());
    assert!(branches(&sandbox).contains(&"feat/existente".to_string()));
}

#[test]
fn branch_existente_que_nao_existe_em_lugar_nenhum_e_recusada() {
    let sandbox = Sandbox::with_repo();
    let request = WorktreeRequest {
        branch: Some("feat/fantasma".to_string()),
        existing_branch: true,
        ..WorktreeRequest::default()
    };
    let error = create_request(&sandbox, "card", &request).err().expect("deveria falhar");
    assert!(matches!(error, WorktreeError::BranchNotFound(_)), "{error:?}");
}

#[test]
fn branch_remota_existente_vira_branch_local_rastreando_o_remoto() {
    let sandbox = Sandbox::with_repo();
    with_origin(&sandbox);
    let sha = branch_with_commit(&sandbox, "feat/remota", "remota\n");
    git_in(&sandbox.project, &["push", "origin", "feat/remota"]);
    git_in(&sandbox.project, &["branch", "-D", "feat/remota"]);
    let request = WorktreeRequest {
        branch: Some("origin/feat/remota".to_string()),
        existing_branch: true,
        ..WorktreeRequest::default()
    };
    let worktree = create_request(&sandbox, "card", &request).expect("worktree criado");
    assert_eq!(worktree.branch, "feat/remota");
    assert_eq!(head_of(&worktree.path, "HEAD"), sha);
    assert_eq!(
        git_in(&worktree.path, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/feat/remota"
    );
}

#[test]
fn pull_request_e_buscado_do_remoto_e_vira_a_base_da_branch_do_card() {
    let sandbox = Sandbox::with_repo();
    with_origin(&sandbox);
    let sha = branch_with_commit(&sandbox, "feat/pr", "do pr\n");
    git_in(&sandbox.project, &["push", "origin", "feat/pr:refs/pull/7/head"]);
    git_in(&sandbox.project, &["branch", "-D", "feat/pr"]);
    let request = WorktreeRequest {
        branch: Some("feat/pr".to_string()),
        pull_request: Some(7),
        ..WorktreeRequest::default()
    };
    let worktree = create_request(&sandbox, "card", &request).expect("worktree criado");
    assert_eq!(worktree.branch, "feat/pr");
    assert_eq!(head_of(&worktree.path, "HEAD"), sha);
    assert_eq!(read(&worktree.path.join(SHARED_FILE)), "do pr\n");
}

#[test]
fn copia_do_checkout_leva_alteracoes_nao_commitadas_e_arquivos_novos_sem_mexer_na_origem() {
    let sandbox = Sandbox::with_repo();
    fs::write(sandbox.project.join(SHARED_FILE), "editado\n").unwrap();
    fs::create_dir_all(sandbox.project.join("novo")).unwrap();
    fs::write(sandbox.project.join("novo/arquivo.txt"), "novo\n").unwrap();
    fs::write(sandbox.project.join("staged.txt"), "staged\n").unwrap();
    git_in(&sandbox.project, &["add", "staged.txt"]);
    let request = WorktreeRequest {
        copy_from: Some(CopySource {
            path: sandbox.project.clone(),
            include_changes: true,
        }),
        ..WorktreeRequest::default()
    };
    let worktree = create_request(&sandbox, "card", &request).expect("worktree criado");
    assert_eq!(read(&worktree.path.join(SHARED_FILE)), "editado\n");
    assert_eq!(read(&worktree.path.join("novo/arquivo.txt")), "novo\n");
    assert_eq!(read(&worktree.path.join("staged.txt")), "staged\n");
    assert_eq!(read(&sandbox.project.join(SHARED_FILE)), "editado\n");
    assert!(git_in(&sandbox.project, &["status", "--porcelain"]).contains("staged.txt"));
}

#[test]
fn copia_de_outro_worktree_parte_do_head_dele_e_sem_alteracoes_nao_leva_pendencias() {
    let sandbox = Sandbox::with_repo();
    let first = create_item(&sandbox, "primeiro").expect("primeiro worktree");
    fs::write(first.path.join(SHARED_FILE), "commit do primeiro\n").unwrap();
    git_in(&first.path, &["add", "."]);
    commit(&first.path, "primeiro");
    fs::write(first.path.join("pendente.txt"), "pendente\n").unwrap();
    let request = WorktreeRequest {
        copy_from: Some(CopySource {
            path: first.path.clone(),
            include_changes: false,
        }),
        ..WorktreeRequest::default()
    };
    let second = create_request(&sandbox, "segundo", &request).expect("segundo worktree");
    assert_eq!(head_of(&second.path, "HEAD"), head_of(&first.path, "HEAD"));
    assert!(!second.path.join("pendente.txt").exists());
}

#[test]
fn alteracoes_que_nao_aplicam_na_base_escolhida_desfazem_o_worktree_e_a_branch() {
    let sandbox = Sandbox::with_repo();
    branch_with_commit(&sandbox, "feat/divergente", "outra coisa\n");
    fs::write(sandbox.project.join(SHARED_FILE), "editado\n").unwrap();
    let request = WorktreeRequest {
        base_ref: Some("feat/divergente".to_string()),
        copy_from: Some(CopySource {
            path: sandbox.project.clone(),
            include_changes: true,
        }),
        ..WorktreeRequest::default()
    };
    let error = create_request(&sandbox, "card", &request).err().expect("deveria falhar");
    assert!(matches!(error, WorktreeError::Git(_)), "{error:?}");
    assert!(!sandbox.worktrees.join("card").exists());
    assert!(!branches(&sandbox).contains(&"vokia/card".to_string()));
}

#[test]
fn worktreeinclude_copia_arquivos_ignorados_literais_e_ignora_glob_negacao_e_saida_da_pasta() {
    let sandbox = Sandbox::with_repo();
    fs::write(sandbox.project.join(".gitignore"), ".env\nconfig/\n").unwrap();
    fs::write(
        sandbox.project.join(WORKTREE_INCLUDE_FILE),
        "# segredos\n.env\n./config\n*.log\n!.env\n../fora.txt\nnao-existe.txt\n",
    )
    .unwrap();
    git_in(&sandbox.project, &["add", "."]);
    commit(&sandbox.project, "include");
    fs::write(sandbox.project.join(".env"), "SEGREDO=1\n").unwrap();
    fs::create_dir_all(sandbox.project.join("config/sub")).unwrap();
    fs::write(sandbox.project.join("config/sub/local.json"), "{}").unwrap();
    fs::write(sandbox.project.join("debug.log"), "log").unwrap();
    fs::write(sandbox.root.join("fora.txt"), "fora").unwrap();
    let worktree = create_item(&sandbox, "card").expect("worktree criado");
    assert_eq!(read(&worktree.path.join(".env")), "SEGREDO=1\n");
    assert_eq!(read(&worktree.path.join("config/sub/local.json")), "{}");
    assert!(!worktree.path.join("debug.log").exists());
    assert!(!sandbox.worktrees.join("fora.txt").exists());
    assert_eq!(
        worktree_include_entries(&sandbox.project),
        vec![PathBuf::from(".env"), PathBuf::from("config"), PathBuf::from("nao-existe.txt")]
    );
}

#[test]
fn ensure_devolve_a_branch_real_do_worktree_criado_com_nome_proprio() {
    let sandbox = Sandbox::with_repo();
    let request = WorktreeRequest {
        branch: Some("feat/nome-proprio".to_string()),
        ..WorktreeRequest::default()
    };
    create_request(&sandbox, "card", &request).expect("worktree criado");
    let again = ensure_item(&sandbox, "card").expect("reaproveitado");
    assert_eq!(again.branch, "feat/nome-proprio");
}

#[test]
fn listagem_traz_branches_locais_e_remotas_e_os_worktrees_com_pendencia() {
    let sandbox = Sandbox::with_repo();
    with_origin(&sandbox);
    git_in(&sandbox.project, &["fetch", "origin"]);
    let worktree = create_item(&sandbox, "card").expect("worktree criado");
    fs::write(worktree.path.join("pendente.txt"), "x").unwrap();
    let branches = tauri::async_runtime::block_on(list_branches(&sandbox.project)).expect("branches");
    assert!(branches.iter().any(|b| b.name == MAIN_BRANCH && b.current && !b.remote));
    assert!(branches.iter().any(|b| b.name == "origin/main" && b.remote));
    assert!(!branches.iter().any(|b| b.name.ends_with("HEAD")));
    let worktrees = tauri::async_runtime::block_on(list_worktrees(&sandbox.project)).expect("worktrees");
    assert_eq!(worktrees.len(), 2);
    assert!(worktrees[0].is_main && !worktrees[0].dirty);
    assert_eq!(worktrees[1].branch.as_deref(), Some("vokia/card"));
    assert!(worktrees[1].dirty);
}

#[test]
fn copy_paths_copia_arquivos_locais_configurados_no_projeto() {
    let sandbox = Sandbox::with_repo();
    fs::write(sandbox.project.join(".env.local"), "API_KEY=123\n").unwrap();
    fs::write(sandbox.project.join(".npmrc"), "registry=https://example.com\n").unwrap();
    let accelerate = WorktreeAccelerate {
        copy_paths: Some(".env.local, .npmrc, ../escapa".to_string()),
        cache_node: false,
        cache_rust: false,
    };
    let worktree = tauri::async_runtime::block_on(create_with_options(
        &sandbox.project,
        &sandbox.worktrees,
        "card-copy",
        &WorktreeRequest::default(),
        None,
        &accelerate,
    ))
    .expect("worktree criado");
    assert_eq!(
        fs::read_to_string(worktree.path.join(".env.local")).unwrap(),
        "API_KEY=123\n"
    );
    assert_eq!(
        fs::read_to_string(worktree.path.join(".npmrc")).unwrap(),
        "registry=https://example.com\n"
    );
}

#[test]
fn cache_node_reaproveita_node_modules_quando_lockfile_bate_e_cai_para_setup_se_divergir() {
    let sandbox = Sandbox::with_repo();
    fs::write(sandbox.project.join("package-lock.json"), "{\"lockfileVersion\":3}").unwrap();
    git_in(&sandbox.project, &["add", "package-lock.json"]);
    commit(&sandbox.project, "add lockfile");

    fs::create_dir_all(sandbox.project.join("node_modules/pkg")).unwrap();
    fs::write(sandbox.project.join("node_modules/pkg/index.js"), "ok").unwrap();

    let accelerate = WorktreeAccelerate {
        copy_paths: None,
        cache_node: true,
        cache_rust: false,
    };
    let wt_same = tauri::async_runtime::block_on(create_with_options(
        &sandbox.project,
        &sandbox.worktrees,
        "card-node-ok",
        &WorktreeRequest::default(),
        Some(SETUP_FAILS),
        &accelerate,
    ))
    .expect("lockfile idêntico deve linkar node_modules e pular setup");
    assert!(wt_same.path.join("node_modules/pkg/index.js").is_file());

    // Altera o lockfile no projeto principal sem commitar: o worktree terá o lockfile antigo, divergindo.
    fs::write(sandbox.project.join("package-lock.json"), "{\"lockfileVersion\":99}").unwrap();
    let wt_div = tauri::async_runtime::block_on(create_with_options(
        &sandbox.project,
        &sandbox.worktrees,
        "card-node-div",
        &WorktreeRequest::default(),
        Some(SETUP_OK),
        &accelerate,
    ))
    .expect("lockfile divergente deve cair para setup_command");
    assert!(wt_div.path.join(SETUP_MARK).exists());
}

#[test]
fn cache_rust_injeta_cargo_target_dir_compartilhado() {
    let sandbox = Sandbox::new();
    assert!(cargo_target_env(&sandbox.project, false).is_none());
    let (key, val) = cargo_target_env(&sandbox.project, true).expect("CARGO_TARGET_DIR esperado");
    assert_eq!(key, "CARGO_TARGET_DIR");
    assert!(val.ends_with(".vokia-cargo-target"));
}

#[test]
fn cache_worktree_linka_bun_monorepo_caches_e_copia_env_locais() {
    let sandbox = Sandbox::with_repo();
    // Subpasta de 1 nível (estilo monorepo como desktop/) com bun.lock e .env local.
    fs::create_dir_all(sandbox.project.join("desktop")).unwrap();
    fs::write(sandbox.project.join("desktop/bun.lock"), "{ \"lockfileVersion\": 1 }\n").unwrap();
    fs::write(sandbox.project.join("uv.lock"), "version = 1\n").unwrap();
    git_in(&sandbox.project, &["add", "desktop/bun.lock", "uv.lock"]);
    commit(&sandbox.project, "add monorepo and python lockfiles");

    // Arquivos locais não versionados e caches de build no checkout principal.
    fs::write(sandbox.project.join(".env.local"), "SECRET=abc\n").unwrap();
    fs::write(sandbox.project.join("desktop/.env"), "PORT=1420\n").unwrap();
    fs::create_dir_all(sandbox.project.join("desktop/node_modules/vue")).unwrap();
    fs::write(sandbox.project.join("desktop/node_modules/vue/index.js"), "ok").unwrap();
    fs::create_dir_all(sandbox.project.join(".turbo/runs")).unwrap();
    fs::write(sandbox.project.join(".turbo/runs/hit.json"), "{}").unwrap();
    fs::create_dir_all(sandbox.project.join("desktop/.next/cache")).unwrap();
    fs::write(sandbox.project.join("desktop/.next/cache/build.bin"), "1").unwrap();
    fs::create_dir_all(sandbox.project.join(".venv/bin")).unwrap();
    fs::write(sandbox.project.join(".venv/bin/python"), "ok").unwrap();

    let accelerate = WorktreeAccelerate {
        copy_paths: None,
        cache_node: true,
        cache_rust: true,
    };
    let wt = tauri::async_runtime::block_on(create_with_options(
        &sandbox.project,
        &sandbox.worktrees,
        "wt-cache-full",
        &WorktreeRequest::default(),
        Some(SETUP_FAILS),
        &accelerate,
    ))
    .expect("worktree deve reaproveitar node_modules de subpasta, caches e .env");

    assert!(wt.path.join("desktop/node_modules/vue/index.js").is_file());
    assert_eq!(fs::read_to_string(wt.path.join(".env.local")).unwrap(), "SECRET=abc\n");
    assert_eq!(fs::read_to_string(wt.path.join("desktop/.env")).unwrap(), "PORT=1420\n");
    assert!(wt.path.join(".turbo/runs/hit.json").is_file());
    assert!(wt.path.join("desktop/.next/cache/build.bin").is_file());
    assert!(wt.path.join(".venv/bin/python").is_file());
}

#[test]
fn teardown_nao_executa_em_worktree_sujo_e_executa_quando_limpo() {
    let sandbox = Sandbox::with_repo();
    let wt = create_item(&sandbox, "card-teardown-dirty").expect("worktree");
    let marker = sandbox.root.join("teardown-ran.txt");
    let teardown_cmd = format!("echo ran > {}", marker.display());

    // Worktree sujo: deve manter e NÃO rodar teardown.
    fs::write(wt.path.join("untracked.txt"), "pendente").unwrap();
    let (outcome, warning) = tauri::async_runtime::block_on(
        super::lifecycle::cleanup_done_with_teardown(
            &sandbox.project,
            &sandbox.worktrees,
            "card-teardown-dirty",
            Some(&teardown_cmd),
        ),
    )
    .expect("cleanup dirty");
    assert_eq!(outcome, CleanupOutcome::Kept(KeepReason::UncommittedChanges));
    assert!(warning.is_none());
    assert!(!marker.exists(), "teardown não pode rodar quando o worktree está sujo");

    // Limpando o worktree, o teardown executa e o worktree é removido.
    fs::remove_file(wt.path.join("untracked.txt")).unwrap();
    let (outcome_clean, _) = tauri::async_runtime::block_on(
        super::lifecycle::cleanup_done_with_teardown(
            &sandbox.project,
            &sandbox.worktrees,
            "card-teardown-dirty",
            Some(&teardown_cmd),
        ),
    )
    .expect("cleanup clean");
    assert_eq!(outcome_clean, CleanupOutcome::Removed);
    assert!(marker.exists(), "teardown deve rodar quando o worktree é removido");
}

#[test]
fn copy_included_rejeita_symlink_na_raiz() {
    let sandbox = Sandbox::new();
    let outside = sandbox.root.join("segredo.txt");
    fs::write(&outside, "confidencial").unwrap();
    let link_path = sandbox.project.join("link-secreto.txt");

    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&outside, &link_path).is_ok();
    #[cfg(not(windows))]
    let linked = std::os::unix::fs::symlink(&outside, &link_path).is_ok();

    if !linked {
        // Sem privilégio de symlink no ambiente Windows: valida ao menos o caminho normal sem erro.
        return;
    }

    fs::write(sandbox.project.join(WORKTREE_INCLUDE_FILE), "link-secreto.txt\n").unwrap();
    let target = sandbox.root.join("wt-target");
    fs::create_dir_all(&target).unwrap();
    super::copy::copy_included_with_extra(&sandbox.project, &target, &[]).expect("copy_included");
    assert!(
        !target.join("link-secreto.txt").exists(),
        "symlink na raiz de .worktreeinclude não pode ser copiado"
    );
}
