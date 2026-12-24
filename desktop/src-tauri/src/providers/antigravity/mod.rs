use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde_json::Value as Json;
use url::Url;

use crate::providers::ProviderProtocol;
use crate::pty::session_resume::{
    dirs_home, extract_flag_value, has_any_flag, is_safe_session_token, is_uuid_like, modified_ms,
    normalize_path_key, program_stem, push_unique, PtySessionDriver,
};

pub struct AntigravityPtyDriver;

pub static ANTIGRAVITY_PTY_DRIVER: AntigravityPtyDriver = AntigravityPtyDriver;

fn file_uri_to_normalized_path(uri: &str) -> Option<String> {
    Url::parse(uri)
        .ok()
        .and_then(|u| u.to_file_path().ok())
        .map(|p| normalize_path_key(&p.to_string_lossy()))
}

impl PtySessionDriver for AntigravityPtyDriver {
    fn id(&self) -> &'static str {
        "antigravity"
    }

    fn matches_program(&self, stem: &str) -> bool {
        matches!(stem, "agy" | "antigravity")
    }

    fn matches_provider(&self, provider_id: &str, _protocol: ProviderProtocol) -> bool {
        provider_id == "antigravity"
    }

    fn apply_resume_args(&self, args: &mut Vec<String>, session_id: &str) -> bool {
        if has_any_flag(
            args,
            &["--resume", "--conversation", "-r", "-c", "--continue"],
        ) {
            return false;
        }
        args.push("--resume".to_string());
        args.push(session_id.to_string());
        true
    }

    fn storage_roots(&self, _provider_env: &BTreeMap<String, String>) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(home) = dirs_home() {
            push_unique(&mut dirs, home.join(".gemini").join("antigravity-cli"));
        }
        dirs
    }

    fn extract_resume_id_from_tokens(&self, tokens: &[&str]) -> Option<String> {
        if !tokens
            .iter()
            .any(|t| matches!(program_stem(t).as_str(), "agy" | "antigravity"))
        {
            return None;
        }
        let id = extract_flag_value(tokens, &["--resume", "--conversation", "-r"])?;
        (is_uuid_like(id) || is_safe_session_token(id)).then(|| id.to_string())
    }

    fn session_exists(&self, roots: &[PathBuf], session_id: &str, _cwd: &str) -> bool {
        for dir in roots {
            if dir
                .join("conversations")
                .join(format!("{session_id}.db"))
                .is_file()
            {
                return true;
            }
        }
        false
    }

    fn snapshot_existing_ids(&self, roots: &[PathBuf], _cwd: &str) -> HashSet<String> {
        let mut ids = HashSet::new();
        for dir in roots {
            let Ok(entries) = fs::read_dir(dir.join("conversations")) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("db") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        ids.insert(stem.to_string());
                    }
                }
            }
        }
        ids
    }

    fn list_session_candidates(
        &self,
        roots: &[PathBuf],
        cwd_key: &str,
        min_time_ms: Option<u64>,
    ) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        let min_ms = min_time_ms.unwrap_or(0);
        for dir in roots {
            let conv_dir = dir.join("conversations");
            let meta_path = dir.join("cache").join("conversation_metadata.json");
            if let Ok(raw) = fs::read_to_string(&meta_path) {
                if let Ok(parsed) = serde_json::from_str::<Json>(&raw) {
                    if let Some(convs) = parsed.get("conversations").and_then(Json::as_object) {
                        for (id, entry) in convs {
                            let db_file = conv_dir.join(format!("{id}.db"));
                            if !db_file.is_file() {
                                continue;
                            }
                            let mtime = modified_ms(&db_file);
                            let updated_ms = entry
                                .get("summary")
                                .and_then(|s| s.get("UpdatedAt"))
                                .and_then(Json::as_str)
                                .and_then(|ts| chrono::DateTime::parse_from_rfc3339(ts).ok())
                                .map(|dt| dt.timestamp_millis().max(0) as u64)
                                .unwrap_or(0)
                                .max(mtime);
                            if updated_ms < min_ms {
                                continue;
                            }
                            let matches_cwd = if cwd_key.is_empty() {
                                true
                            } else {
                                entry
                                    .get("summary")
                                    .and_then(|s| s.get("WorkspaceURIs"))
                                    .and_then(Json::as_array)
                                    .is_some_and(|uris| {
                                        uris.iter()
                                            .filter_map(Json::as_str)
                                            .filter_map(file_uri_to_normalized_path)
                                            .any(|p| p == cwd_key)
                                    })
                            };
                            if matches_cwd {
                                out.push((id.clone(), updated_ms));
                            }
                        }
                    }
                }
            }

            let last_path = dir.join("cache").join("last_conversations.json");
            if let Ok(raw) = fs::read_to_string(&last_path) {
                if let Ok(parsed) = serde_json::from_str::<Json>(&raw) {
                    if let Some(map) = parsed.as_object() {
                        for (raw_dir, val) in map {
                            let Some(id) = val.as_str() else {
                                continue;
                            };
                            if !cwd_key.is_empty() && normalize_path_key(raw_dir) != cwd_key {
                                continue;
                            }
                            let db_file = conv_dir.join(format!("{id}.db"));
                            if db_file.is_file() {
                                let mtime = modified_ms(&db_file);
                                if mtime >= min_ms
                                    && !out.iter().any(|(existing, _)| existing == id)
                                {
                                    out.push((id.to_string(), mtime));
                                }
                            }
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
    use std::time::{SystemTime, UNIX_EPOCH};
    use crate::pty::session_resume::{
        discover_session_id, extract_resume_session_id_from_output, new_uuid_v4,
        session_exists_on_disk, snapshot_existing_session_ids,
    };

    #[test]
    fn extracts_antigravity_resume_and_discovers_metadata_candidate() {
        assert_eq!(
            extract_resume_session_id_from_output(
                &ANTIGRAVITY_PTY_DRIVER,
                "agy --conversation 4a936d60-d264-4909-b412-3132c33a5917\n"
            )
            .as_deref(),
            Some("4a936d60-d264-4909-b412-3132c33a5917")
        );

        let root = crate::test_dirs::temp_dir().join(format!("vokia-agy-drv-{}", new_uuid_v4().unwrap()));
        let cwd = root.join("Vokia");
        fs::create_dir_all(&cwd).unwrap();
        let cwd_str = cwd.to_string_lossy().to_string();
        let agy_dir = root.join("agy");
        fs::create_dir_all(agy_dir.join("conversations")).unwrap();
        fs::create_dir_all(agy_dir.join("cache")).unwrap();

        let old_id = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
        fs::write(agy_dir.join("conversations").join(format!("{old_id}.db")), b"x").unwrap();

        let roots = vec![agy_dir.clone()];
        assert!(session_exists_on_disk(&ANTIGRAVITY_PTY_DRIVER, &roots, old_id, &cwd_str));
        let pre = snapshot_existing_session_ids(&ANTIGRAVITY_PTY_DRIVER, &roots, &cwd_str);
        assert!(pre.contains(old_id));

        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        let new_id = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
        fs::write(agy_dir.join("conversations").join(format!("{new_id}.db")), b"x").unwrap();
        let uri = Url::from_file_path(&cwd).unwrap().to_string();
        fs::write(
            agy_dir.join("cache").join("conversation_metadata.json"),
            serde_json::json!({
                "conversations": {
                    new_id: {
                        "summary": {
                            "ID": new_id,
                            "WorkspaceURIs": [uri],
                            "UpdatedAt": chrono::Utc::now().to_rfc3339()
                        }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        assert_eq!(
            discover_session_id(&ANTIGRAVITY_PTY_DRIVER, &roots, &cwd_str, now_ms, &pre, &HashSet::new())
                .as_deref(),
            Some(new_id)
        );
        let _ = fs::remove_dir_all(&root);
    }
}
