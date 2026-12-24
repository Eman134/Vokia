use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use super::git_checkpoint;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffScope {
    LastTurn,
    #[default]
    Card,
    BranchVsMain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDiffFile {
    pub path: String,
    pub additions: u32,
    pub deletions: u32,
    pub patch: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDiffReport {
    pub scope: DiffScope,
    pub files: Vec<CardDiffFile>,
    pub total_additions: u32,
    pub total_deletions: u32,
    pub base_ref: String,
    pub head_ref: String,
    pub has_worktree: bool,
    pub reason: Option<String>,
}

fn run_git(repo_dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_dir).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::silent_process::CREATE_NO_WINDOW);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("Falha ao executar git {}: {e}", args.join(" ")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("git {} retornou erro", args.join(" "))
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn detect_base_branch(repo_dir: &Path) -> String {
    for candidate in ["main", "master", "develop", "origin/main", "origin/master"] {
        if run_git(repo_dir, &["rev-parse", "--verify", candidate]).is_ok() {
            return candidate.to_string();
        }
    }
    "HEAD~1".to_string()
}

fn parse_numstat(raw: &str) -> HashMap<String, (u32, u32)> {
    let mut map = HashMap::new();
    for line in raw.lines().filter(|l| !l.trim().is_empty()) {
        let mut parts = line.splitn(3, '\t');
        let add = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        let del = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        if let Some(path) = parts.next() {
            map.insert(path.trim().to_string(), (add, del));
        }
    }
    map
}

fn split_file_patches(raw_diff: &str) -> HashMap<String, String> {
    let mut patches = HashMap::new();
    let mut current_path: Option<String> = None;
    let mut buf = String::new();

    for line in raw_diff.lines() {
        if line.starts_with("diff --git ") {
            if let Some(path) = current_path.take() {
                patches.insert(path, std::mem::take(&mut buf));
            }
            let path = line
                .split(" b/")
                .nth(1)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            current_path = Some(path);
            buf.push_str(line);
            buf.push('\n');
        } else if current_path.is_some() {
            buf.push_str(line);
            buf.push('\n');
        }
    }
    if let Some(path) = current_path {
        patches.insert(path, buf);
    }
    patches
}

pub fn compute_card_diff(
    worktree_dir: &Path,
    card_id: &str,
    scope: DiffScope,
) -> Result<CardDiffReport, String> {
    if !worktree_dir.is_dir() {
        return Ok(CardDiffReport {
            scope,
            files: Vec::new(),
            total_additions: 0,
            total_deletions: 0,
            base_ref: String::new(),
            head_ref: String::new(),
            has_worktree: false,
            reason: Some("O card não possui worktree ativo.".to_string()),
        });
    }

    let (base_ref, head_ref, numstat_args, diff_args): (String, String, Vec<String>, Vec<String>) =
        match scope {
            DiffScope::LastTurn => {
                let checkpoints = git_checkpoint::list_turn_checkpoints(worktree_dir, Some(card_id))?;
                if checkpoints.is_empty() {
                    return Ok(CardDiffReport {
                        scope,
                        files: Vec::new(),
                        total_additions: 0,
                        total_deletions: 0,
                        base_ref: String::new(),
                        head_ref: "working-tree".to_string(),
                        has_worktree: true,
                        reason: Some("Nenhum checkpoint de turno registrado para este card.".to_string()),
                    });
                }
                let latest = &checkpoints[0].ref_name;
                (
                    latest.clone(),
                    "working-tree".to_string(),
                    vec!["diff".into(), "--numstat".into(), latest.clone()],
                    vec!["diff".into(), latest.clone()],
                )
            }
            DiffScope::Card => {
                let base = detect_base_branch(worktree_dir);
                let merge_base = run_git(worktree_dir, &["merge-base", "HEAD", &base])
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|_| base.clone());
                (
                    merge_base.clone(),
                    "working-tree".to_string(),
                    vec!["diff".into(), "--numstat".into(), merge_base.clone()],
                    vec!["diff".into(), merge_base],
                )
            }
            DiffScope::BranchVsMain => {
                let base = detect_base_branch(worktree_dir);
                let range = format!("{base}...HEAD");
                (
                    base,
                    "HEAD".to_string(),
                    vec!["diff".into(), "--numstat".into(), range.clone()],
                    vec!["diff".into(), range],
                )
            }
        };

    let numstat_refs: Vec<&str> = numstat_args.iter().map(String::as_str).collect();
    let diff_refs: Vec<&str> = diff_args.iter().map(String::as_str).collect();
    let numstat_raw = run_git(worktree_dir, &numstat_refs)?;
    let diff_raw = run_git(worktree_dir, &diff_refs)?;

    let stats = parse_numstat(&numstat_raw);
    let mut patches = split_file_patches(&diff_raw);

    let mut paths: Vec<String> = stats.keys().cloned().collect();
    paths.sort();

    let mut total_additions = 0;
    let mut total_deletions = 0;
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let (additions, deletions) = stats.get(&path).copied().unwrap_or((0, 0));
        total_additions += additions;
        total_deletions += deletions;
        let patch = patches.remove(&path).unwrap_or_default();
        files.push(CardDiffFile {
            path,
            additions,
            deletions,
            patch,
        });
    }

    Ok(CardDiffReport {
        scope,
        files,
        total_additions,
        total_deletions,
        base_ref,
        head_ref,
        has_worktree: true,
        reason: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT_DIFF_REPO: AtomicU32 = AtomicU32::new(0);

    fn temp_repo() -> std::path::PathBuf {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-card-diff-{}-{}",
            std::process::id(),
            NEXT_DIFF_REPO.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        run_git(&dir, &["init", "-b", "main"]).unwrap();
        run_git(&dir, &["config", "user.name", "Test"]).unwrap();
        run_git(&dir, &["config", "user.email", "test@local"]).unwrap();
        fs::write(dir.join("a.txt"), "line1\n").unwrap();
        run_git(&dir, &["add", "."]).unwrap();
        run_git(&dir, &["commit", "-m", "init"]).unwrap();
        dir
    }

    #[test]
    fn computes_card_and_last_turn_diff() {
        let dir = temp_repo();
        run_git(&dir, &["checkout", "-b", "vokia/card-38"]).unwrap();
        fs::write(dir.join("a.txt"), "line1\nline2\n").unwrap();
        run_git(&dir, &["add", "."]).unwrap();
        run_git(&dir, &["commit", "-m", "card commit"]).unwrap();

        git_checkpoint::create_turn_checkpoint(&dir, "card-38", 1, "turn 1").unwrap();
        fs::write(dir.join("a.txt"), "line1\nline2\nline3\n").unwrap();

        let card_diff = compute_card_diff(&dir, "card-38", DiffScope::Card).unwrap();
        assert_eq!(card_diff.total_additions, 2);
        assert_eq!(card_diff.files[0].path, "a.txt");

        let turn_diff = compute_card_diff(&dir, "card-38", DiffScope::LastTurn).unwrap();
        assert_eq!(turn_diff.total_additions, 1);
        assert!(turn_diff.files[0].patch.contains("+line3"));

        let branch_diff = compute_card_diff(&dir, "card-38", DiffScope::BranchVsMain).unwrap();
        assert_eq!(branch_diff.total_additions, 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
