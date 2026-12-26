use std::fs;
use super::CODEX_PTY_DRIVER;
use rusqlite::Connection;
use crate::pty::session_resume::{
    extract_resume_session_id_from_output, new_uuid_v4, session_exists_on_disk,
};

#[test]
fn extracts_codex_resume_from_output_and_reads_threads_table() {
    let out = "To continue this session, run \x1b[1mcodex resume 01a25bc0-12cf-70c1-9c83-7695bec7c01d\x1b[0m\r\n";
    assert_eq!(
        extract_resume_session_id_from_output(&CODEX_PTY_DRIVER, out).as_deref(),
        Some("01a25bc0-12cf-70c1-9c83-7695bec7c01d")
    );

    let root = crate::test_dirs::temp_dir().join(format!("vokia-codex-drv-{}", new_uuid_v4().unwrap()));
    fs::create_dir_all(&root).unwrap();
    let db_path = root.join("state_5.sqlite");
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE threads (
                    id TEXT PRIMARY KEY,
                    rollout_path TEXT NOT NULL,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL,
                    source TEXT NOT NULL,
                    cwd TEXT NOT NULL,
                    updated_at_ms INTEGER
                );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO threads VALUES (?1, '', 1000, 1000, 'cli', ?2, 1000000)",
            rusqlite::params![
                "01a25bc0-12cf-70c1-9c83-7695bec7c010",
                r"\\?\C:\Vokia"
            ],
        )
        .unwrap();
    }
    let roots = vec![root.clone()];
    assert!(session_exists_on_disk(
        &CODEX_PTY_DRIVER,
        &roots,
        "01a25bc0-12cf-70c1-9c83-7695bec7c010",
        "C:/Vokia"
    ));
    let _ = fs::remove_dir_all(&root);
}
