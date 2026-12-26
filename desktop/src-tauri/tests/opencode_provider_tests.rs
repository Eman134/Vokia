use super::OPENCODE_PTY_DRIVER;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};
use rusqlite::Connection;
use crate::pty::session_resume::{
    discover_session_id, extract_resume_session_id_from_output, new_uuid_v4,
    session_exists_on_disk, snapshot_existing_session_ids,
};

#[test]
fn extracts_opencode_session_and_discovers_in_sqlite() {
    assert_eq!(
        extract_resume_session_id_from_output(
            &OPENCODE_PTY_DRIVER,
            "Run: opencode -s ses_da40b1707ffefmavTVL9K7M26M\n"
        )
        .as_deref(),
        Some("ses_da40b1707ffefmavTVL9K7M26M")
    );

    let root = crate::test_dirs::temp_dir().join(format!("vokia-oc-drv-{}", new_uuid_v4().unwrap()));
    fs::create_dir_all(&root).unwrap();
    let db_path = root.join("opencode.db");
    let cwd = root.join("Repo");
    let cwd_str = cwd.to_string_lossy().to_string();

    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE session (
                    id TEXT PRIMARY KEY,
                    directory TEXT NOT NULL,
                    time_created INTEGER NOT NULL,
                    time_updated INTEGER NOT NULL
                );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO session VALUES ('ses_old', ?1, 1000, 1000)",
            [&cwd_str],
        )
        .unwrap();
    }
    let roots = vec![db_path.clone()];
    assert!(session_exists_on_disk(&OPENCODE_PTY_DRIVER, &roots, "ses_old", &cwd_str));
    let pre = snapshot_existing_session_ids(&OPENCODE_PTY_DRIVER, &roots, &cwd_str);
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO session VALUES ('ses_new', ?1, ?2, ?2)",
            rusqlite::params![&cwd_str, now_ms as i64],
        )
        .unwrap();
    }
    assert_eq!(
        discover_session_id(&OPENCODE_PTY_DRIVER, &roots, &cwd_str, now_ms, &pre, &Default::default())
            .as_deref(),
        Some("ses_new")
    );
    let _ = fs::remove_dir_all(&root);
}
