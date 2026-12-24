use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

const REF_PREFIX: &str = "refs/vokia/";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnCheckpoint {
    pub ref_name: String,
    pub card_id: String,
    pub turn: u32,
    pub commit: String,
    pub label: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnCheckpointRestore {
    pub restored_ref: String,
    pub backup_ref: Option<String>,
}

fn sanitize_segment(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.contains("..") {
        return Err(format!("Identificador inválido para checkpoint: '{raw}'"));
    }
    Ok(cleaned)
}

fn git_cmd(repo_dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::silent_process::CREATE_NO_WINDOW);
    }
    cmd
}

fn run_git(repo_dir: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> Result<String, String> {
    let mut cmd = git_cmd(repo_dir);
    cmd.args(args);
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let output = cmd
        .output()
        .map_err(|error| format!("Falha ao executar git {}: {error}", args.join(" ")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!(
            "git {} falhou: {}",
            args.join(" "),
            if stderr.is_empty() { "erro desconhecido" } else { &stderr }
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Grava um snapshot completo do working tree (tracked + untracked) em uma ref oculta
/// `refs/vokia/<card>/<turn>` sem alterar `HEAD`, branches ou o índice atual do repositório.
pub fn create_turn_checkpoint(
    repo_dir: &Path,
    card_id: &str,
    turn: u32,
    label: &str,
) -> Result<TurnCheckpoint, String> {
    let safe_card = sanitize_segment(card_id)?;
    let _ = run_git(repo_dir, &["rev-parse", "--is-inside-work-tree"], &[])?;
    let head = run_git(repo_dir, &["rev-parse", "HEAD"], &[])?;

    static NEXT_INDEX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT_INDEX.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp_index = std::env::temp_dir().join(format!(
        "vokia-ckpt-index-{}-{}-{}-{}-{}",
        std::process::id(),
        safe_card,
        turn,
        now_secs(),
        seq
    ));
    let git_dir = run_git(repo_dir, &["rev-parse", "--git-dir"], &[])?;
    let real_index = repo_dir.join(git_dir).join("index");
    if real_index.exists() {
        let _ = fs::copy(&real_index, &temp_index);
    }
    let temp_index_str = temp_index.to_string_lossy().into_owned();
    let index_env = [("GIT_INDEX_FILE", temp_index_str.as_str())];

    let tree_result = (|| -> Result<String, String> {
        run_git(repo_dir, &["add", "-A"], &index_env)?;
        run_git(repo_dir, &["write-tree"], &index_env)
    })();
    let _ = fs::remove_file(&temp_index);
    let tree = tree_result?;

    let clean_label = label.trim().replace(['\r', '\n'], " ");
    let subject = if clean_label.is_empty() {
        format!("vokia checkpoint: {safe_card} turn {turn}")
    } else {
        format!("vokia checkpoint: {safe_card} turn {turn} — {clean_label}")
    };
    let commit = run_git(
        repo_dir,
        &["commit-tree", &tree, "-p", &head, "-m", &subject],
        &[
            ("GIT_AUTHOR_NAME", "Vokia"),
            ("GIT_AUTHOR_EMAIL", "vokia@local"),
            ("GIT_COMMITTER_NAME", "Vokia"),
            ("GIT_COMMITTER_EMAIL", "vokia@local"),
        ],
    )?;

    let ref_name = format!("{REF_PREFIX}{safe_card}/{turn}");
    run_git(repo_dir, &["update-ref", &ref_name, &commit], &[])?;

    Ok(TurnCheckpoint {
        ref_name,
        card_id: safe_card,
        turn,
        commit,
        label: clean_label,
        created_at: now_secs(),
    })
}

pub fn list_turn_checkpoints(
    repo_dir: &Path,
    card_id: Option<&str>,
) -> Result<Vec<TurnCheckpoint>, String> {
    let prefix = match card_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(card) => format!("{REF_PREFIX}{}/", sanitize_segment(card)?),
        None => REF_PREFIX.to_string(),
    };
    let output = run_git(
        repo_dir,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)%09%(objectname)%09%(committerdate:unix)%09%(contents:subject)",
            &prefix,
        ],
        &[],
    )?;
    let mut items = Vec::new();
    for line in output.lines().filter(|l| !l.trim().is_empty()) {
        let mut parts = line.splitn(4, '\t');
        let Some(ref_name) = parts.next() else {
            continue;
        };
        let Some(commit) = parts.next() else {
            continue;
        };
        let created_at = parts.next().and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
        let subject = parts.next().unwrap_or_default();
        let suffix = ref_name.strip_prefix(REF_PREFIX).unwrap_or(ref_name);
        let mut segs = suffix.rsplitn(2, '/');
        let turn = segs
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let parsed_card = segs.next().unwrap_or(suffix).to_string();
        items.push(TurnCheckpoint {
            ref_name: ref_name.to_string(),
            card_id: parsed_card,
            turn,
            commit: commit.to_string(),
            label: subject.to_string(),
            created_at,
        });
    }
    Ok(items)
}

/// Restaura o working tree para um checkpoint `refs/vokia/...`, salvando antes um backup em
/// `refs/vokia/pre-restore/<timestamp>`.
pub fn restore_turn_checkpoint(
    repo_dir: &Path,
    ref_name: &str,
) -> Result<TurnCheckpointRestore, String> {
    let trimmed = ref_name.trim();
    if !trimmed.starts_with(REF_PREFIX) || trimmed.contains("..") {
        return Err(format!("Referência de checkpoint inválida: '{trimmed}'"));
    }
    let _ = run_git(repo_dir, &["rev-parse", "--verify", trimmed], &[])?;

    let backup_ref = create_turn_checkpoint(
        repo_dir,
        "pre-restore",
        (now_secs() % 1_000_000) as u32,
        &format!("backup antes de restaurar {trimmed}"),
    )
    .ok()
    .map(|ckpt| ckpt.ref_name);

    run_git(repo_dir, &["read-tree", "--reset", "-u", trimmed], &[])?;
    run_git(repo_dir, &["clean", "-fd"], &[])?;

    Ok(TurnCheckpointRestore {
        restored_ref: trimmed.to_string(),
        backup_ref,
    })
}

fn validate_ref_name(raw: &str) -> Result<&str, String> {
    let trimmed = raw.trim();
    if !trimmed.starts_with(REF_PREFIX) || trimmed.contains("..") {
        return Err(format!("Referência de checkpoint inválida: '{trimmed}'"));
    }
    Ok(trimmed)
}

pub fn count_restore_files(repo_dir: &Path, ref_name: &str) -> Result<usize, String> {
    let trimmed = validate_ref_name(ref_name)?;
    let _ = run_git(repo_dir, &["rev-parse", "--verify", trimmed], &[])?;
    let tracked = run_git(repo_dir, &["diff", "--name-only", trimmed], &[])?;
    let untracked = run_git(repo_dir, &["ls-files", "--others", "--exclude-standard"], &[])?;
    let mut files = std::collections::HashSet::new();
    for line in tracked.lines().chain(untracked.lines()) {
        let name = line.trim();
        if !name.is_empty() {
            files.insert(name.to_string());
        }
    }
    Ok(files.len())
}

pub fn diff_turn_checkpoints(
    repo_dir: &Path,
    from_ref: &str,
    to_ref: Option<&str>,
) -> Result<String, String> {
    let from = validate_ref_name(from_ref)?;
    let _ = run_git(repo_dir, &["rev-parse", "--verify", from], &[])?;
    match to_ref.map(str::trim).filter(|s| !s.is_empty()) {
        Some(to) => {
            let to = validate_ref_name(to)?;
            let _ = run_git(repo_dir, &["rev-parse", "--verify", to], &[])?;
            run_git(repo_dir, &["diff", from, to], &[])
        }
        None => run_git(repo_dir, &["diff", from], &[]),
    }
}

pub fn delete_card_checkpoints(repo_dir: &Path, card_id: &str) -> Result<usize, String> {
    let prefix = format!("{REF_PREFIX}{}/", sanitize_segment(card_id)?);
    let output = run_git(
        repo_dir,
        &["for-each-ref", "--format=%(refname)", &prefix],
        &[],
    )?;
    let mut removed = 0;
    for line in output.lines().map(str::trim).filter(|l| !l.is_empty()) {
        run_git(repo_dir, &["update-ref", "-d", line], &[])?;
        removed += 1;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT_REPO: AtomicU32 = AtomicU32::new(0);

    fn temp_git_repo() -> std::path::PathBuf {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-git-ckpt-{}-{}",
            std::process::id(),
            NEXT_REPO.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        run_git(&dir, &["init"], &[]).unwrap();
        fs::write(dir.join("app.txt"), "v1\n").unwrap();
        run_git(&dir, &["add", "."], &[]).unwrap();
        run_git(
            &dir,
            &["commit", "-m", "initial"],
            &[
                ("GIT_AUTHOR_NAME", "Test"),
                ("GIT_AUTHOR_EMAIL", "test@local"),
                ("GIT_COMMITTER_NAME", "Test"),
                ("GIT_COMMITTER_EMAIL", "test@local"),
            ],
        )
        .unwrap();
        dir
    }

    #[test]
    fn create_list_and_restore_turn_checkpoint() {
        let repo = temp_git_repo();
        fs::write(repo.join("app.txt"), "v2-dirty\n").unwrap();
        fs::write(repo.join("extra.txt"), "untracked-v2\n").unwrap();

        let ckpt = create_turn_checkpoint(&repo, "item-37", 1, "antes do turno 1").unwrap();
        assert_eq!(ckpt.ref_name, "refs/vokia/item-37/1");

        // Modificações posteriores do agente
        fs::write(repo.join("app.txt"), "v3-broken\n").unwrap();
        fs::write(repo.join("garbage.txt"), "lixo\n").unwrap();

        let listed = list_turn_checkpoints(&repo, Some("item-37")).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].commit, ckpt.commit);

        let restored = restore_turn_checkpoint(&repo, &ckpt.ref_name).unwrap();
        assert_eq!(restored.restored_ref, "refs/vokia/item-37/1");
        assert!(restored.backup_ref.is_some());
        assert_eq!(
            fs::read_to_string(repo.join("app.txt")).unwrap().trim(),
            "v2-dirty"
        );
        assert_eq!(
            fs::read_to_string(repo.join("extra.txt")).unwrap().trim(),
            "untracked-v2"
        );
        assert!(!repo.join("garbage.txt").exists());

        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn preview_diff_and_delete_card_checkpoints() {
        let repo = temp_git_repo();
        let ckpt1 = create_turn_checkpoint(&repo, "item-37", 1, "t1").unwrap();
        fs::write(repo.join("app.txt"), "v2\n").unwrap();
        fs::write(repo.join("new.txt"), "hi\n").unwrap();
        let ckpt2 = create_turn_checkpoint(&repo, "item-37", 2, "t2").unwrap();

        let diff = diff_turn_checkpoints(&repo, &ckpt1.ref_name, Some(&ckpt2.ref_name)).unwrap();
        assert!(diff.contains("app.txt"));
        assert!(diff.contains("+v2"));

        fs::write(repo.join("app.txt"), "v3\n").unwrap();
        let count = count_restore_files(&repo, &ckpt1.ref_name).unwrap();
        assert_eq!(count, 2);

        let deleted = delete_card_checkpoints(&repo, "item-37").unwrap();
        assert_eq!(deleted, 2);
        assert!(list_turn_checkpoints(&repo, Some("item-37")).unwrap().is_empty());

        let _ = fs::remove_dir_all(&repo);
    }
}
