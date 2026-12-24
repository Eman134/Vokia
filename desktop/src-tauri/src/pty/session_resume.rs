use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{Connection, OpenFlags};

use crate::providers::ProviderProtocol;

const SQLITE_BUSY_TIMEOUT_MS: u64 = 100;
pub const CLOCK_SKEW_GRACE_MS: u64 = 5_000;

/// Contrato polimórfico implementado por cada provedor em sua própria pasta.
/// O núcleo `pty` depende apenas desta abstração (inversão de dependência).
pub trait PtySessionDriver: Send + Sync {
    fn id(&self) -> &'static str;

    /// Correspondência direta pelo nome do executável (ex.: `claude`, `codex`, `agy`).
    fn matches_program(&self, program_stem: &str) -> bool;

    /// Correspondência por id e protocolo do provedor quando o comando não é um wrapper de shell.
    fn matches_provider(&self, provider_id: &str, protocol: ProviderProtocol) -> bool;

    fn supports_session_resume(&self) -> bool {
        true
    }

    fn supports_preassigned_session_id(&self) -> bool {
        false
    }

    /// Sessão que o processo `pid` tem aberta agora, para CLIs que publicam esse vínculo.
    fn session_id_of_process(&self, _roots: &[PathBuf], _pid: u32, _spawned_at_ms: u64) -> Option<String> {
        None
    }

    /// A CLI implementa `settled_since_ms`.
    fn supports_hibernation(&self) -> bool {
        false
    }

    /// Última atividade gravada da sessão, só quando o turno terminou e nada ficou agendado para acordá-la.
    /// `None` quando a CLI não permite saber: o processo não pode ser fechado sem risco de perder trabalho.
    fn settled_since_ms(&self, _roots: &[PathBuf], _session_id: &str, _cwd: &str) -> Option<u64> {
        None
    }

    fn model_flag<'a>(&self, _custom_flag: Option<&'a str>) -> &'a str {
        "--model"
    }

    fn apply_fresh_session_id(&self, _args: &mut Vec<String>, _session_id: &str) -> bool {
        false
    }

    fn apply_resume_args(&self, _args: &mut Vec<String>, _session_id: &str) -> bool {
        false
    }

    fn append_initial_context(&self, _args: &mut Vec<String>, _context: &str) {}

    fn storage_roots(&self, _provider_env: &BTreeMap<String, String>) -> Vec<PathBuf> {
        Vec::new()
    }

    fn extract_resume_id_from_tokens(&self, _tokens: &[&str]) -> Option<String> {
        None
    }

    fn session_exists(&self, _roots: &[PathBuf], _session_id: &str, _cwd: &str) -> bool {
        false
    }

    fn snapshot_existing_ids(&self, roots: &[PathBuf], cwd: &str) -> HashSet<String> {
        let cwd_key = effective_cwd_key(cwd);
        self.list_session_candidates(roots, &cwd_key, None)
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    fn list_session_candidates(
        &self,
        _roots: &[PathBuf],
        _cwd_key: &str,
        _min_time_ms: Option<u64>,
    ) -> Vec<(String, u64)> {
        Vec::new()
    }
}

pub fn new_uuid_v4() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("Falha ao gerar UUID de sessão: {e}"))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Ok(format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    ))
}

pub fn program_stem(program: &str) -> String {
    Path::new(program.trim())
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn is_shell_or_runner_stem(stem: &str) -> bool {
    matches!(
        stem,
        "sh" | "bash"
            | "zsh"
            | "fish"
            | "cmd"
            | "pwsh"
            | "powershell"
            | "npx"
            | "node"
            | "python"
            | "python3"
            | "op"
    )
}

/// Resolve polimorficamente o driver de sessão adequado entre os registrados.
pub fn resolve_driver<'a>(
    drivers: &[&'a dyn PtySessionDriver],
    fallback: &'a dyn PtySessionDriver,
    provider_id: &str,
    protocol: ProviderProtocol,
    program: &str,
) -> &'a dyn PtySessionDriver {
    let stem = program_stem(program);
    if let Some(driver) = drivers.iter().copied().find(|d| d.matches_program(&stem)) {
        return driver;
    }
    if is_shell_or_runner_stem(&stem) {
        return fallback;
    }
    let normalized_id = provider_id.trim().to_ascii_lowercase();
    if let Some(driver) = drivers
        .iter()
        .copied()
        .find(|d| d.matches_provider(&normalized_id, protocol))
    {
        return driver;
    }
    fallback
}

/// Função global única para extrair o ID de resume da saída do PTY delegando ao driver polimórfico.
pub fn extract_resume_session_id_from_output(
    driver: &dyn PtySessionDriver,
    raw_output: &str,
) -> Option<String> {
    if !driver.supports_session_resume() {
        return None;
    }
    let cleaned = strip_ansi(raw_output);
    for line in cleaned.lines().rev() {
        let tokens: Vec<&str> = line
            .split_whitespace()
            .map(|t| t.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | ',' | ';')))
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            continue;
        }
        if let Some(id) = driver.extract_resume_id_from_tokens(&tokens) {
            return Some(id);
        }
    }
    None
}

/// Função global única para verificar se uma sessão salva ainda existe em disco antes de retomar.
pub fn session_exists_on_disk(
    driver: &dyn PtySessionDriver,
    roots: &[PathBuf],
    session_id: &str,
    cwd: &str,
) -> bool {
    if !driver.supports_session_resume() {
        return false;
    }
    let id = session_id.trim();
    if id.is_empty() {
        return false;
    }
    driver.session_exists(roots, id, cwd)
}

/// Função global única para tirar o snapshot de sessões já existentes antes do spawn.
pub fn snapshot_existing_session_ids(
    driver: &dyn PtySessionDriver,
    roots: &[PathBuf],
    cwd: &str,
) -> HashSet<String> {
    if !driver.supports_session_resume() {
        return HashSet::new();
    }
    driver.snapshot_existing_ids(roots, cwd)
}

/// Função global única para descobrir a sessão recém-criada por um terminal no `cwd`.
pub fn discover_session_id(
    driver: &dyn PtySessionDriver,
    roots: &[PathBuf],
    cwd: &str,
    spawned_at_ms: u64,
    pre_existing: &HashSet<String>,
    claimed: &HashSet<String>,
) -> Option<String> {
    if !driver.supports_session_resume() {
        return None;
    }
    let cwd_key = effective_cwd_key(cwd);
    let min_time_ms = spawned_at_ms.saturating_sub(CLOCK_SKEW_GRACE_MS);

    driver
        .list_session_candidates(roots, &cwd_key, Some(min_time_ms))
        .into_iter()
        .filter(|(id, ts)| *ts >= min_time_ms && !pre_existing.contains(id) && !claimed.contains(id))
        .max_by_key(|(_, ts)| *ts)
        .map(|(id, _)| id)
}

pub fn env_value(provider_env: &BTreeMap<String, String>, key: &str) -> Option<String> {
    provider_env
        .get(key)
        .map(String::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            std::env::var(key)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        })
}

pub fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

pub fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !list.iter().any(|existing| existing == &path) {
        list.push(path);
    }
}

pub fn normalize_path_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let without_prefix = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix("//?/"))
        .unwrap_or(trimmed);
    let mut normalized = without_prefix.replace('\\', "/");
    while normalized.len() > 1 && normalized.ends_with('/') {
        if normalized.len() == 3 && normalized.as_bytes()[1] == b':' {
            break;
        }
        normalized.pop();
    }
    #[cfg(windows)]
    {
        normalized.make_ascii_lowercase();
    }
    normalized
}

pub fn effective_cwd_key(cwd: &str) -> String {
    let key = normalize_path_key(cwd);
    if !key.is_empty() {
        return key;
    }
    std::env::current_dir()
        .ok()
        .map(|p| normalize_path_key(&p.to_string_lossy()))
        .unwrap_or_default()
}

pub fn is_uuid_like(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (idx, &b) in bytes.iter().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

pub fn is_safe_session_token(token: &str) -> bool {
    !token.is_empty()
        && !token.starts_with('-')
        && token.len() <= 128
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

pub fn has_any_flag(args: &[String], flags: &[&str]) -> bool {
    args.iter().any(|arg| {
        flags
            .iter()
            .any(|flag| arg == flag || arg.starts_with(&format!("{flag}=")))
    })
}

pub fn has_subcommand(args: &[String], sub: &str) -> bool {
    args.iter().any(|arg| arg == sub)
}

pub fn extract_flag_value<'a>(tokens: &[&'a str], flags: &[&str]) -> Option<&'a str> {
    for (idx, token) in tokens.iter().enumerate() {
        for flag in flags {
            if *token == *flag {
                return tokens.get(idx + 1).copied();
            }
            if let Some(rest) = token.strip_prefix(&format!("{flag}=")) {
                if !rest.is_empty() {
                    return Some(rest);
                }
            }
        }
    }
    None
}

pub fn modified_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn open_readonly_sqlite(path: &Path) -> Option<Connection> {
    if !path.is_file() {
        return None;
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(SQLITE_BUSY_TIMEOUT_MS));
    Some(conn)
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
            continue;
        }
        if ch == '\r' {
            continue;
        }
        out.push(ch);
    }
    out
}

pub fn is_missing_session_error(raw_output: &str) -> bool {
    let lower = strip_ansi(raw_output).to_ascii_lowercase();
    lower.contains("no conversation found")
        || lower.contains("no previous sessions found")
        || lower.contains("session not found")
        || lower.contains("unknown session")
        || lower.contains("invalid session")
        || (lower.contains("conversation") && lower.contains("not found"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    struct FakeDriver {
        candidates: Vec<(String, u64)>,
        exists: bool,
    }

    impl PtySessionDriver for FakeDriver {
        fn id(&self) -> &'static str {
            "fake"
        }

        fn matches_program(&self, stem: &str) -> bool {
            stem == "fakecli"
        }

        fn matches_provider(&self, provider_id: &str, _protocol: ProviderProtocol) -> bool {
            provider_id == "fake"
        }

        fn extract_resume_id_from_tokens(&self, tokens: &[&str]) -> Option<String> {
            extract_flag_value(tokens, &["--fake-resume"]).map(ToString::to_string)
        }

        fn session_exists(&self, _roots: &[PathBuf], _session_id: &str, _cwd: &str) -> bool {
            self.exists
        }

        fn list_session_candidates(
            &self,
            _roots: &[PathBuf],
            _cwd_key: &str,
            _min_time_ms: Option<u64>,
        ) -> Vec<(String, u64)> {
            self.candidates.clone()
        }
    }

    struct FallbackDriver;

    impl PtySessionDriver for FallbackDriver {
        fn id(&self) -> &'static str {
            "fallback"
        }

        fn matches_program(&self, _stem: &str) -> bool {
            false
        }

        fn matches_provider(&self, _provider_id: &str, _protocol: ProviderProtocol) -> bool {
            false
        }

        fn supports_session_resume(&self) -> bool {
            false
        }
    }

    #[test]
    fn generates_valid_uuid_v4() {
        let a = new_uuid_v4().unwrap();
        let b = new_uuid_v4().unwrap();
        assert_ne!(a, b);
        assert!(is_uuid_like(&a));
        assert!(is_uuid_like(&b));
        assert_eq!(&a[14..15], "4");
    }

    #[test]
    fn resolves_driver_polymorphically_and_guards_shell_wrappers() {
        let fake = FakeDriver {
            candidates: Vec::new(),
            exists: false,
        };
        let fallback = FallbackDriver;
        let drivers: [&dyn PtySessionDriver; 1] = [&fake];

        assert_eq!(
            resolve_driver(&drivers, &fallback, "custom", ProviderProtocol::GenericCli, "fakecli").id(),
            "fake"
        );
        assert_eq!(
            resolve_driver(&drivers, &fallback, "fake", ProviderProtocol::GenericCli, "other").id(),
            "fake"
        );
        assert_eq!(
            resolve_driver(&drivers, &fallback, "fake", ProviderProtocol::GenericCli, "pwsh").id(),
            "fallback"
        );
    }

    #[test]
    fn global_functions_dispatch_to_driver_and_filter_claimed_or_stale_candidates() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let fake = FakeDriver {
            candidates: vec![
                ("old-id".to_string(), now_ms - 60_000),
                ("pre-id".to_string(), now_ms + 100),
                ("claimed-id".to_string(), now_ms + 200),
                ("winner-id".to_string(), now_ms + 300),
            ],
            exists: true,
        };

        let out = "\x1b[32mResume:\x1b[0m\r\nfakecli --fake-resume \"abc-123\"\r\n";
        assert_eq!(
            extract_resume_session_id_from_output(&fake, out).as_deref(),
            Some("abc-123")
        );
        assert!(session_exists_on_disk(&fake, &[], "abc-123", "C:/Vokia"));

        let pre = HashSet::from(["pre-id".to_string()]);
        let claimed = HashSet::from(["claimed-id".to_string()]);
        assert_eq!(
            discover_session_id(&fake, &[], "C:/Vokia", now_ms, &pre, &claimed).as_deref(),
            Some("winner-id")
        );
    }
}
