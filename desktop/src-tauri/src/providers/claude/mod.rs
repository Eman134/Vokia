mod transcript;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::providers::ProviderProtocol;
use crate::pty::session_resume::{
    dirs_home, env_value, extract_flag_value, has_any_flag, is_safe_session_token, is_uuid_like,
    modified_ms, push_unique, PtySessionDriver, CLOCK_SKEW_GRACE_MS,
};

const APPEND_SYSTEM_PROMPT_FLAG: &str = "--append-system-prompt";

pub struct ClaudePtyDriver;

pub static CLAUDE_PTY_DRIVER: ClaudePtyDriver = ClaudePtyDriver;

pub fn encode_project_dir(cwd: &str) -> String {
    cwd.trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect()
}

// Procura primeiro na pasta do cwd; a sessão pode ter sido gravada em outra (worktree, pasta renomeada).
fn session_file(roots: &[PathBuf], session_id: &str, cwd: &str) -> Option<PathBuf> {
    let filename = format!("{session_id}.jsonl");
    let has_content = |path: &Path| path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0);
    let encoded_cwd = (!cwd.trim().is_empty()).then(|| encode_project_dir(cwd));
    roots.iter().find_map(|projects_dir| {
        encoded_cwd
            .iter()
            .map(|encoded| projects_dir.join(encoded).join(&filename))
            .find(|path| has_content(path))
            .or_else(|| {
                fs::read_dir(projects_dir)
                    .ok()?
                    .flatten()
                    .map(|entry| entry.path().join(&filename))
                    .find(|path| has_content(path))
            })
    })
}

impl PtySessionDriver for ClaudePtyDriver {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn matches_program(&self, stem: &str) -> bool {
        stem == "claude"
    }

    fn matches_provider(&self, provider_id: &str, protocol: ProviderProtocol) -> bool {
        provider_id == "claude" || protocol == ProviderProtocol::ClaudeLive
    }

    fn supports_preassigned_session_id(&self) -> bool {
        true
    }

    // O Claude Code grava `<config>/sessions/<pid>.json` e o atualiza no `/clear` e no `/resume`.
    fn session_id_of_process(&self, roots: &[PathBuf], pid: u32, spawned_at_ms: u64) -> Option<String> {
        roots.iter().find_map(|projects_dir| {
            let path = projects_dir.parent()?.join("sessions").join(format!("{pid}.json"));
            let entry: serde_json::Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
            // PID reaproveitado pelo sistema: o arquivo de um processo anterior não vale.
            if entry.get("startedAt")?.as_u64()? < spawned_at_ms.saturating_sub(CLOCK_SKEW_GRACE_MS) {
                return None;
            }
            let id = entry.get("sessionId")?.as_str()?;
            is_uuid_like(id).then(|| id.to_string())
        })
    }

    fn apply_fresh_session_id(&self, args: &mut Vec<String>, session_id: &str) -> bool {
        if has_any_flag(
            args,
            &["--session-id", "--resume", "-r", "--continue", "-c"],
        ) {
            return false;
        }
        args.push("--session-id".to_string());
        args.push(session_id.to_string());
        true
    }

    fn apply_resume_args(&self, args: &mut Vec<String>, session_id: &str) -> bool {
        if has_any_flag(
            args,
            &["--resume", "-r", "--continue", "-c", "--session-id"],
        ) {
            return false;
        }
        args.push("--resume".to_string());
        args.push(session_id.to_string());
        true
    }

    fn append_initial_context(&self, args: &mut Vec<String>, context: &str) {
        args.push(APPEND_SYSTEM_PROMPT_FLAG.to_string());
        args.push(context.to_string());
    }

    fn storage_roots(&self, provider_env: &BTreeMap<String, String>) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(dir) = env_value(provider_env, "CLAUDE_CONFIG_DIR") {
            push_unique(&mut dirs, PathBuf::from(dir).join("projects"));
        }
        if let Some(home) = dirs_home() {
            push_unique(&mut dirs, home.join(".claude").join("projects"));
        }
        dirs
    }

    fn extract_resume_id_from_tokens(&self, tokens: &[&str]) -> Option<String> {
        let id = extract_flag_value(tokens, &["--resume", "-r"])?;
        (is_uuid_like(id) || is_safe_session_token(id)).then(|| id.to_string())
    }

    fn session_exists(&self, roots: &[PathBuf], session_id: &str, cwd: &str) -> bool {
        session_file(roots, session_id, cwd).is_some()
    }

    fn supports_hibernation(&self) -> bool {
        true
    }

    fn settled_since_ms(&self, roots: &[PathBuf], session_id: &str, cwd: &str) -> Option<u64> {
        let path = session_file(roots, session_id, cwd)?;
        transcript::is_settled(&path).then(|| modified_ms(&path))
    }

    fn list_session_candidates(
        &self,
        roots: &[PathBuf],
        cwd_key: &str,
        _min_time_ms: Option<u64>,
    ) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        let encoded_target = (!cwd_key.is_empty()).then(|| encode_project_dir(cwd_key));

        for projects_dir in roots {
            let Ok(dirs) = fs::read_dir(projects_dir) else {
                continue;
            };
            for dir_entry in dirs.flatten() {
                let dir_path = dir_entry.path();
                if !dir_path.is_dir() {
                    continue;
                }
                if let Some(ref expected) = encoded_target {
                    let dir_name = dir_entry.file_name().to_string_lossy().to_string();
                    if !dir_name.eq_ignore_ascii_case(expected) {
                        continue;
                    }
                }
                let Ok(files) = fs::read_dir(&dir_path) else {
                    continue;
                };
                for file in files.flatten() {
                    let path = file.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                        continue;
                    }
                    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if is_uuid_like(stem) {
                        out.push((stem.to_string(), modified_ms(&path)));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "../../../tests/claude_provider_tests.rs"]
mod tests;
