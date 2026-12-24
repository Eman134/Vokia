use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::i18n::{self, Locale};

use super::git_repo::GitRepo;
use super::git_sync::{run_sync, SyncAction};
use super::git_sync_failure::SyncFailure;
use super::git_sync_progress::{LineSplitter, SyncStage, SyncStep};

const LOCALE: Locale = Locale::EnUs;
static SANDBOX_SEQ: AtomicU32 = AtomicU32::new(0);

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let id = SANDBOX_SEQ.fetch_add(1, Ordering::SeqCst);
        let root = crate::test_dirs::temp_dir().join(format!("vokia-git-sync-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn remote(&self) -> PathBuf {
        let remote = self.root.join("remote.git");
        fs::create_dir_all(&remote).unwrap();
        Self::git(&remote, &["init", "--bare", "-b", "main"]);
        remote
    }

    fn clone_of(&self, remote: &Path, name: &str) -> PathBuf {
        let dir = self.root.join(name);
        Self::git(&self.root, &["clone", remote.to_str().unwrap(), name]);
        dir
    }

    fn commit(dir: &Path, file: &str, content: &str) {
        fs::write(dir.join(file), content).unwrap();
        Self::git(dir, &["add", "."]);
        Self::git(dir, &["commit", "-m", file]);
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn sync(dir: &Path, action: SyncAction) -> (Result<String, String>, Vec<SyncStep>) {
    let git = GitRepo::locate(dir, LOCALE).expect("git no PATH");
    let mut steps = Vec::new();
    let result = tauri::async_runtime::block_on(run_sync(&git, action, |step| steps.push(step)));
    (result, steps)
}

fn text(key: &str) -> &'static str {
    i18n::text(LOCALE, key)
}

#[test]
fn push_sem_upstream_publica_a_branch_e_pull_traz_o_que_o_outro_clone_enviou() {
    let sandbox = Sandbox::new();
    let remote = sandbox.remote();
    let first = sandbox.clone_of(&remote, "first");
    Sandbox::commit(&first, "a.txt", "a");
    let (published, steps) = sync(&first, SyncAction::Push);
    assert!(published.is_ok(), "{published:?}");
    assert_eq!(steps.first().map(|step| step.stage), Some(SyncStage::Connecting));

    let second = sandbox.clone_of(&remote, "second");
    Sandbox::commit(&first, "b.txt", "b");
    assert!(sync(&first, SyncAction::Push).0.is_ok());
    assert!(sync(&second, SyncAction::Fetch).0.is_ok());
    assert!(sync(&second, SyncAction::Pull).0.is_ok());
    assert!(second.join("b.txt").exists());
}

#[test]
fn push_rejeitado_orienta_a_fazer_pull() {
    let sandbox = Sandbox::new();
    let remote = sandbox.remote();
    let first = sandbox.clone_of(&remote, "first");
    Sandbox::commit(&first, "a.txt", "a");
    assert!(sync(&first, SyncAction::Push).0.is_ok());
    let second = sandbox.clone_of(&remote, "second");
    Sandbox::commit(&second, "b.txt", "b");
    assert!(sync(&second, SyncAction::Push).0.is_ok());

    Sandbox::commit(&first, "c.txt", "c");
    let error = sync(&first, SyncAction::Push).0.unwrap_err();
    assert!(error.starts_with(text("commands.workspaceTree.sync.rejected")), "{error}");
}

#[test]
fn pull_com_historico_divergido_explica_em_vez_de_mesclar() {
    let sandbox = Sandbox::new();
    let remote = sandbox.remote();
    let first = sandbox.clone_of(&remote, "first");
    Sandbox::commit(&first, "a.txt", "a");
    assert!(sync(&first, SyncAction::Push).0.is_ok());
    let second = sandbox.clone_of(&remote, "second");
    Sandbox::commit(&second, "b.txt", "b");
    assert!(sync(&second, SyncAction::Push).0.is_ok());

    Sandbox::commit(&first, "c.txt", "c");
    assert!(sync(&first, SyncAction::Fetch).0.is_ok());
    let error = sync(&first, SyncAction::Pull).0.unwrap_err();
    assert!(error.starts_with(text("commands.workspaceTree.sync.diverged")), "{error}");
    assert!(!first.join("b.txt").exists());
}

#[test]
fn pull_sem_upstream_nao_chama_o_git() {
    let sandbox = Sandbox::new();
    let repo = sandbox.root.join("solo");
    fs::create_dir_all(&repo).unwrap();
    Sandbox::git(&repo, &["init", "-b", "main"]);
    Sandbox::commit(&repo, "a.txt", "a");
    let (result, steps) = sync(&repo, SyncAction::Pull);
    assert_eq!(result.unwrap_err(), text("commands.workspaceTree.sync.noUpstream"));
    assert!(steps.is_empty());
}

#[test]
fn push_sem_remoto_configurado_avisa() {
    let sandbox = Sandbox::new();
    let repo = sandbox.root.join("solo");
    fs::create_dir_all(&repo).unwrap();
    Sandbox::git(&repo, &["init", "-b", "main"]);
    Sandbox::commit(&repo, "a.txt", "a");
    let error = sync(&repo, SyncAction::Push).0.unwrap_err();
    assert_eq!(error, text("commands.workspaceTree.sync.noRemote"));
}

#[test]
fn remoto_inexistente_vira_repositorio_nao_encontrado() {
    let sandbox = Sandbox::new();
    let remote = sandbox.remote();
    let first = sandbox.clone_of(&remote, "first");
    Sandbox::commit(&first, "a.txt", "a");
    Sandbox::git(&first, &["remote", "set-url", "origin", sandbox.root.join("nao-existe.git").to_str().unwrap()]);
    let error = sync(&first, SyncAction::Fetch).0.unwrap_err();
    assert!(error.starts_with(text("commands.workspaceTree.sync.repositoryNotFound")), "{error}");
}

#[test]
fn classifica_falhas_comuns_do_remoto() {
    let cases = [
        ("remote: error: GH006: Protected branch update failed", SyncFailure::ProtectedBranch),
        ("fatal: Authentication failed for 'https://x'", SyncFailure::Authentication),
        ("fatal: could not read Username for 'https://github.com': terminal prompts disabled", SyncFailure::Authentication),
        ("git@github.com: Permission denied (publickey).", SyncFailure::Authentication),
        ("fatal: unable to access 'https://x': The requested URL returned error: 403", SyncFailure::Authentication),
        ("remote: Repository not found.", SyncFailure::RepositoryNotFound),
        ("fatal: Not possible to fast-forward, aborting.", SyncFailure::Diverged),
        ("error: Your local changes to the following files would be overwritten by merge:", SyncFailure::LocalChanges),
        ("! [rejected] main -> main (fetch first)", SyncFailure::Rejected),
        ("fatal: unable to access 'https://x': Could not resolve host: github.com", SyncFailure::Network),
        ("fatal: You are not currently on a branch.", SyncFailure::DetachedHead),
        ("algo que ninguém previu", SyncFailure::Other),
    ];
    for (stderr, expected) in cases {
        assert_eq!(SyncFailure::classify(stderr), expected, "{stderr}");
    }
}

#[test]
fn interpreta_linhas_de_progresso_do_git() {
    let step = SyncStep::parse("Writing objects:  45% (9/20), 1.2 KiB | 1.2 MiB/s").unwrap();
    assert_eq!((step.stage, step.percent), (SyncStage::Writing, Some(45)));
    let remote = SyncStep::parse("remote: Resolving deltas: 100% (3/3), done.").unwrap();
    assert_eq!((remote.stage, remote.percent), (SyncStage::Resolving, Some(100)));
    assert_eq!(SyncStep::parse("remote: Create a pull request for 'x'").unwrap().stage, SyncStage::Remote);
    assert!(SyncStep::parse("fatal: algo").is_none());
}

#[test]
fn separa_linhas_terminadas_em_cr_e_lf_mesmo_cortadas_entre_blocos() {
    let mut splitter = LineSplitter::default();
    let mut lines = Vec::new();
    splitter.feed(b"Receiving objects:  10%\rReceiving obj", |line| lines.push(line.to_string()));
    splitter.feed(b"ects:  20%\rdone\n", |line| lines.push(line.to_string()));
    splitter.finish(|line| lines.push(line.to_string()));
    assert_eq!(lines, ["Receiving objects:  10%", "Receiving objects:  20%", "done"]);
}
