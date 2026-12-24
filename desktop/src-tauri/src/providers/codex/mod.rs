use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value as Json;

use crate::providers::ProviderProtocol;
use crate::pty::session_resume::{
    dirs_home, env_value, has_subcommand, is_uuid_like, modified_ms, normalize_path_key,
    open_readonly_sqlite, program_stem, push_unique, PtySessionDriver,
};

const SECONDS_IN_DAY: i64 = 86_400;

pub struct CodexPtyDriver;

pub static CODEX_PTY_DRIVER: CodexPtyDriver = CodexPtyDriver;

impl PtySessionDriver for CodexPtyDriver {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn matches_program(&self, stem: &str) -> bool {
        stem == "codex"
    }

    fn matches_provider(&self, provider_id: &str, protocol: ProviderProtocol) -> bool {
        provider_id == "codex"
            || matches!(
                protocol,
                ProviderProtocol::CodexAppServer | ProviderProtocol::CodexJsonl
            )
    }

    fn model_flag<'a>(&self, _custom_flag: Option<&'a str>) -> &'a str {
        "-m"
    }

    fn apply_resume_args(&self, args: &mut Vec<String>, session_id: &str) -> bool {
        if has_subcommand(args, "resume") {
            return false;
        }
        args.insert(0, "resume".to_string());
        args.push(session_id.to_string());
        true
    }

    fn storage_roots(&self, provider_env: &BTreeMap<String, String>) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(dir) = env_value(provider_env, "CODEX_HOME") {
            push_unique(&mut dirs, PathBuf::from(dir));
        }
        if let Some(home) = dirs_home() {
            push_unique(&mut dirs, home.join(".codex"));
        }
        dirs
    }

    fn extract_resume_id_from_tokens(&self, tokens: &[&str]) -> Option<String> {
        for pair in tokens.windows(2) {
            if program_stem(pair[0]) == "codex" && pair[1] == "resume" {
                if let Some(id) = tokens.iter().rev().find(|t| is_uuid_like(t)) {
                    return Some((*id).to_string());
                }
            }
        }
        None
    }

    fn session_exists(&self, roots: &[PathBuf], session_id: &str, _cwd: &str) -> bool {
        for home in roots {
            if let Some(conn) = open_readonly_sqlite(&home.join("state_5.sqlite")) {
                let exists: Option<i64> = conn
                    .query_row(
                        "SELECT 1 FROM threads WHERE id = ?1 LIMIT 1",
                        [session_id],
                        |r| r.get(0),
                    )
                    .ok();
                if exists.is_some() {
                    return true;
                }
            }
            if rollout_exists(&home.join("sessions"), session_id) {
                return true;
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
        let min_secs = min_time_ms.map(|ms| (ms / 1000) as i64).unwrap_or(0);

        for home in roots {
            if let Some(conn) = open_readonly_sqlite(&home.join("state_5.sqlite")) {
                let sql = if min_time_ms.is_some() {
                    "SELECT id, cwd, COALESCE(updated_at_ms, updated_at * 1000) \
                     FROM threads WHERE source = 'cli' AND updated_at >= ?1 ORDER BY updated_at DESC LIMIT 100"
                } else {
                    "SELECT id, cwd, COALESCE(updated_at_ms, updated_at * 1000) \
                     FROM threads WHERE source = 'cli' ORDER BY updated_at DESC LIMIT 200"
                };
                if let Ok(mut stmt) = conn.prepare(sql) {
                    let map_row =
                        |row: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, i64)> {
                            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                        };
                    let rows = if min_time_ms.is_some() {
                        stmt.query_map([min_secs], map_row)
                    } else {
                        stmt.query_map([], map_row)
                    };
                    if let Ok(rows) = rows {
                        for row in rows.flatten() {
                            let (id, row_cwd, ts_ms) = row;
                            if cwd_key.is_empty() || normalize_path_key(&row_cwd) == cwd_key {
                                out.push((id, ts_ms.max(0) as u64));
                            }
                        }
                    }
                }
            }

            // Também lê rollouts recentes de hoje/ontem para não depender de flush no sqlite.
            for day_dir in recent_day_dirs(&home.join("sessions")) {
                let Ok(entries) = fs::read_dir(day_dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                        continue;
                    }
                    let mtime = modified_ms(&path);
                    if min_time_ms.is_some_and(|min| mtime < min) {
                        continue;
                    }
                    if let Some((id, row_cwd, source)) = read_rollout_meta(&path) {
                        if source == "cli"
                            && (cwd_key.is_empty() || normalize_path_key(&row_cwd) == cwd_key)
                        {
                            out.push((id, mtime));
                        }
                    }
                }
            }
        }
        out
    }
}

fn rollout_exists(sessions_dir: &Path, id: &str) -> bool {
    let suffix = format!("-{id}.jsonl");
    let mut stack = vec![(sessions_dir.to_path_buf(), 0u8)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && depth < 3 {
                stack.push((path, depth + 1));
            } else if path.is_file() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(&suffix) {
                    return true;
                }
            }
        }
    }
    false
}

fn recent_day_dirs(sessions_dir: &Path) -> Vec<PathBuf> {
    if !sessions_dir.is_dir() {
        return Vec::new();
    }
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut dirs = Vec::new();
    for offset in [0, -SECONDS_IN_DAY, SECONDS_IN_DAY] {
        if let Some(dt) = chrono::DateTime::from_timestamp(now_secs + offset, 0) {
            let p = sessions_dir
                .join(dt.format("%Y").to_string())
                .join(dt.format("%m").to_string())
                .join(dt.format("%d").to_string());
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    dirs
}

fn read_rollout_meta(path: &Path) -> Option<(String, String, String)> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let mut first_line = String::new();
    reader.read_line(&mut first_line).ok()?;
    let val: Json = serde_json::from_str(&first_line).ok()?;
    if val.get("type").and_then(Json::as_str) != Some("session_meta") {
        return None;
    }
    let payload = val.get("payload")?;
    let id = payload.get("id").and_then(Json::as_str)?.to_string();
    let cwd = payload
        .get("cwd")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let source = payload
        .get("source")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    Some((id, cwd, source))
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
