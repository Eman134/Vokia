use std::fs;
use std::path::Path;
use std::process::Command;

use crate::i18n::Locale;

use super::access::WorkspaceRoot;
use super::file_diff::read_file_diff;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn repo(name: &str) -> WorkspaceRoot {
    let path = crate::test_dirs::temp_dir().join(format!("vokia-file-diff-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    git(&path, &["init", "-q"]);
    WorkspaceRoot { path, locale: Locale::EnUs }
}

fn diff_of(root: &WorkspaceRoot, file: &str, content: &str) -> (Option<String>, usize) {
    let (status, lines) = tauri::async_runtime::block_on(read_file_diff(root, file, content));
    let changed = lines.iter().filter(|line| line.kind == "add" || line.kind == "del").count();
    (status, changed)
}

#[test]
fn arquivo_modificado_traz_status_e_diff_contra_o_head() {
    let root = repo("modified");
    fs::write(root.path.join("a.txt"), "um\ndois\n").unwrap();
    git(&root.path, &["add", "."]);
    git(&root.path, &["commit", "-q", "-m", "a"]);
    fs::write(root.path.join("a.txt"), "um\ntres\n").unwrap();
    assert_eq!(diff_of(&root, "a.txt", "um\ntres\n"), (Some("modified".to_string()), 2));
    let _ = fs::remove_dir_all(&root.path);
}

#[test]
fn arquivo_novo_vira_todo_adicionado_sem_depender_do_diff() {
    let root = repo("untracked");
    fs::write(root.path.join("base.txt"), "x").unwrap();
    git(&root.path, &["add", "."]);
    git(&root.path, &["commit", "-q", "-m", "base"]);
    fs::write(root.path.join("novo.txt"), "a\nb\nc\n").unwrap();
    assert_eq!(diff_of(&root, "novo.txt", "a\nb\nc\n"), (Some("untracked".to_string()), 3));
    let _ = fs::remove_dir_all(&root.path);
}

#[test]
fn repositorio_sem_commits_ainda_mostra_o_diff_do_indice() {
    let root = repo("no-head");
    fs::write(root.path.join("a.txt"), "um\n").unwrap();
    git(&root.path, &["add", "."]);
    let (status, _) = diff_of(&root, "a.txt", "um\n");
    assert_eq!(status.as_deref(), Some("added"));
    let _ = fs::remove_dir_all(&root.path);
}
