use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::providers::ProviderProtocol;
use crate::pty::session_resume::{
    env_value, extract_flag_value, has_any_flag, is_safe_session_token, normalize_path_key,
    open_readonly_sqlite, program_stem, push_unique, PtySessionDriver,
};
use crate::usage::readers::opencode::default_opencode_data_dirs;

pub struct OpenCodePtyDriver;

pub static OPENCODE_PTY_DRIVER: OpenCodePtyDriver = OpenCodePtyDriver;

impl PtySessionDriver for OpenCodePtyDriver {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn matches_program(&self, stem: &str) -> bool {
        stem == "opencode"
    }

    fn matches_provider(&self, provider_id: &str, protocol: ProviderProtocol) -> bool {
        provider_id == "opencode" || protocol == ProviderProtocol::OpenCodeJson
    }

    fn model_flag<'a>(&self, _custom_flag: Option<&'a str>) -> &'a str {
        "-m"
    }

    fn apply_resume_args(&self, args: &mut Vec<String>, session_id: &str) -> bool {
        if has_any_flag(args, &["-s", "--session", "-c", "--continue"]) {
            return false;
        }
        args.push("-s".to_string());
        args.push(session_id.to_string());
        true
    }

    fn storage_roots(&self, provider_env: &BTreeMap<String, String>) -> Vec<PathBuf> {
        let mut dbs = Vec::new();
        if let Some(dir) = env_value(provider_env, "OPENCODE_DATA_DIR") {
            push_unique(&mut dbs, PathBuf::from(dir).join("opencode.db"));
        }
        if let Some(dir) = env_value(provider_env, "XDG_DATA_HOME") {
            push_unique(&mut dbs, PathBuf::from(dir).join("opencode").join("opencode.db"));
        }
        for dir in default_opencode_data_dirs() {
            push_unique(&mut dbs, dir.join("opencode.db"));
        }
        dbs
    }

    fn extract_resume_id_from_tokens(&self, tokens: &[&str]) -> Option<String> {
        if !tokens.iter().any(|t| program_stem(t) == "opencode") {
            return None;
        }
        let id = extract_flag_value(tokens, &["-s", "--session"])?;
        is_safe_session_token(id).then(|| id.to_string())
    }

    fn session_exists(&self, roots: &[PathBuf], session_id: &str, _cwd: &str) -> bool {
        for db_path in roots {
            let Some(conn) = open_readonly_sqlite(db_path) else {
                continue;
            };
            for table in ["session", "session_v2"] {
                let query = format!("SELECT 1 FROM {table} WHERE id = ?1 LIMIT 1");
                if let Ok(mut stmt) = conn.prepare(&query) {
                    if stmt.query_row([session_id], |_| Ok(())).is_ok() {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn list_session_candidates(
        &self,
        roots: &[PathBuf],
        cwd_key: &str,
        min_time_ms: Option<u64>,
    ) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        let min_val = min_time_ms.unwrap_or(0) as i64;
        for db_path in roots {
            let Some(conn) = open_readonly_sqlite(db_path) else {
                continue;
            };
            for table in ["session", "session_v2"] {
                let sql = if min_time_ms.is_some() {
                    format!(
                        "SELECT id, directory, time_created FROM {table} \
                         WHERE time_created >= ?1 ORDER BY time_updated DESC LIMIT 100"
                    )
                } else {
                    format!(
                        "SELECT id, directory, time_created FROM {table} \
                         ORDER BY time_updated DESC LIMIT 200"
                    )
                };
                let Ok(mut stmt) = conn.prepare(&sql) else {
                    continue;
                };
                let map_row =
                    |row: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, i64)> {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    };
                let rows = if min_time_ms.is_some() {
                    stmt.query_map([min_val], map_row)
                } else {
                    stmt.query_map([], map_row)
                };
                if let Ok(rows) = rows {
                    for row in rows.flatten() {
                        let (id, dir, created) = row;
                        if cwd_key.is_empty() || normalize_path_key(&dir) == cwd_key {
                            out.push((id, created.max(0) as u64));
                        }
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
