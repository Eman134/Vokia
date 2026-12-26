use super::{compute_card_diff, run_git, DiffScope};
use crate::orchestrator::git_checkpoint;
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
