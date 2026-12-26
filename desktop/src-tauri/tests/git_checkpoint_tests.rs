use std::fs;
use super::{
    count_restore_files, create_turn_checkpoint, delete_card_checkpoints, diff_turn_checkpoints,
    list_turn_checkpoints, restore_turn_checkpoint, run_git,
};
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
