use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde_json::Value as Json;

use crate::providers::ProviderProtocol;
use crate::pty::session_resume::{
    dirs_home, env_value, extract_flag_value, has_any_flag, is_safe_session_token, is_uuid_like,
    modified_ms, normalize_path_key, program_stem, push_unique, PtySessionDriver,
};

pub struct GeminiCliPtyDriver;

pub static GEMINI_CLI_PTY_DRIVER: GeminiCliPtyDriver = GeminiCliPtyDriver;

impl PtySessionDriver for GeminiCliPtyDriver {
    fn id(&self) -> &'static str {
        "gemini-cli"
    }

    fn matches_program(&self, stem: &str) -> bool {
        stem == "gemini"
    }

    fn matches_provider(&self, provider_id: &str, _protocol: ProviderProtocol) -> bool {
        provider_id == "gemini-cli"
    }

    fn supports_preassigned_session_id(&self) -> bool {
        true
    }

    fn apply_fresh_session_id(&self, args: &mut Vec<String>, session_id: &str) -> bool {
        if has_any_flag(args, &["--session-id", "--resume", "-r"]) {
            return false;
        }
        args.push("--session-id".to_string());
        args.push(session_id.to_string());
        true
    }

    fn apply_resume_args(&self, args: &mut Vec<String>, session_id: &str) -> bool {
        if has_any_flag(args, &["--resume", "-r"]) {
            return false;
        }
        args.push("--resume".to_string());
        args.push(session_id.to_string());
        true
    }

    fn storage_roots(&self, provider_env: &BTreeMap<String, String>) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(dir) = env_value(provider_env, "GEMINI_CLI_HOME") {
            push_unique(&mut dirs, PathBuf::from(dir).join(".gemini").join("tmp"));
        }
        if let Some(home) = dirs_home() {
            push_unique(&mut dirs, home.join(".gemini").join("tmp"));
        }
        dirs
    }

    fn extract_resume_id_from_tokens(&self, tokens: &[&str]) -> Option<String> {
        if !tokens.iter().any(|t| program_stem(t) == "gemini") {
            return None;
        }
        let id = extract_flag_value(tokens, &["--resume", "-r"])?;
        (!id.eq_ignore_ascii_case("latest") && (is_uuid_like(id) || is_safe_session_token(id)))
            .then(|| id.to_string())
    }

    fn session_exists(&self, roots: &[PathBuf], session_id: &str, _cwd: &str) -> bool {
        for tmp_dir in roots {
            let Ok(projects) = fs::read_dir(tmp_dir) else {
                continue;
            };
            for proj in projects.flatten() {
                let chats = proj.path().join("chats");
                let Ok(files) = fs::read_dir(&chats) else {
                    continue;
                };
                for file in files.flatten() {
                    let path = file.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("json") {
                        continue;
                    }
                    if let Ok(raw) = fs::read_to_string(&path) {
                        if let Ok(parsed) = serde_json::from_str::<Json>(&raw) {
                            if parsed.get("sessionId").and_then(Json::as_str) == Some(session_id) {
                                return true;
                            }
                        }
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
        _min_time_ms: Option<u64>,
    ) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        for tmp_dir in roots {
            let Ok(projects) = fs::read_dir(tmp_dir) else {
                continue;
            };
            for proj in projects.flatten() {
                let proj_path = proj.path();
                if !cwd_key.is_empty() {
                    let root_file = proj_path.join(".project_root");
                    if let Ok(raw_root) = fs::read_to_string(&root_file) {
                        if normalize_path_key(&raw_root) != cwd_key {
                            continue;
                        }
                    }
                }
                let chats = proj_path.join("chats");
                let Ok(files) = fs::read_dir(&chats) else {
                    continue;
                };
                for file in files.flatten() {
                    let path = file.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("json") {
                        continue;
                    }
                    if let Ok(raw) = fs::read_to_string(&path) {
                        if let Ok(parsed) = serde_json::from_str::<Json>(&raw) {
                            if let Some(id) = parsed.get("sessionId").and_then(Json::as_str) {
                                out.push((id.to_string(), modified_ms(&path)));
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
    use crate::pty::session_resume::{
        extract_resume_session_id_from_output, new_uuid_v4, session_exists_on_disk,
    };

    #[test]
    fn extracts_gemini_resume_ignoring_latest_and_checks_chat_json() {
        let out = "gemini --resume latest\ngemini -r 9a936d60-d264-4909-b412-3132c33a5917\n";
        assert_eq!(
            extract_resume_session_id_from_output(&GEMINI_CLI_PTY_DRIVER, out).as_deref(),
            Some("9a936d60-d264-4909-b412-3132c33a5917")
        );

        let root = crate::test_dirs::temp_dir().join(format!("vokia-gem-drv-{}", new_uuid_v4().unwrap()));
        let chats = root.join("vokia").join("chats");
        fs::create_dir_all(&chats).unwrap();
        let sid = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
        fs::write(chats.join("session-1.json"), format!(r#"{{"sessionId":"{sid}"}}"#)).unwrap();

        assert!(session_exists_on_disk(&GEMINI_CLI_PTY_DRIVER, &[root.clone()], sid, ""));
        let _ = fs::remove_dir_all(&root);
    }
}
