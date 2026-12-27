use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::i18n::{self, Locale};
use crate::providers::ProviderProtocol;

use super::instruction_excerpt::{clip, InstructionExcerpt};

const ROOT_INSTRUCTION_FILES: &[&str] = &["CLAUDE.md", "AGENTS.md"];
// Por arquivo: o texto vai em toda sessão nova, então um arquivo gigante não pode tomar o prompt.
pub(crate) const ROOT_INSTRUCTIONS_MAX_CHARS: usize = 8000;
pub(super) const GLOBAL_INSTRUCTION_FILE_MAX_CHARS: usize = ROOT_INSTRUCTIONS_MAX_CHARS;
pub(super) const GLOBAL_INSTRUCTIONS_MAX_CHARS: usize = 16_000;

// O Claude roda sem setting sources: sem isto, cada sessão nova gastaria uma ida à API lendo esses arquivos.
pub(crate) fn root_instructions(dir: &Path) -> Vec<(&'static str, InstructionExcerpt)> {
    let mut seen = HashSet::new();
    ROOT_INSTRUCTION_FILES
        .iter()
        .filter_map(|file| {
            let path = dir.join(file);
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
                Err(error) => {
                    crate::diagnostics::log_warn!("Não foi possível ler {}: {error}", path.display());
                    return None;
                }
            };
            let text = text.trim();
            if text.is_empty() || !seen.insert(text.to_string()) {
                return None;
            }
            Some((*file, InstructionExcerpt::of(text, ROOT_INSTRUCTIONS_MAX_CHARS)))
        })
        .collect()
}

pub(super) fn root_section(file: &str, excerpt: &InstructionExcerpt, locale: Locale) -> String {
    let label = i18n::text(locale, "projectContext.rootInstructions");
    format!("{label} ({file}):\n{}", with_omission_note(excerpt, file, locale))
}

// Quem lê precisa saber o que faltou e onde está, para abrir só a seção que a tarefa pede.
fn with_omission_note(excerpt: &InstructionExcerpt, file: &str, locale: Locale) -> String {
    if !excerpt.truncated {
        return excerpt.text.clone();
    }
    let note = if excerpt.omitted.is_empty() {
        i18n::format(locale, "projectContext.truncatedInstructions", &[("file", file)])
    } else {
        let titles = excerpt.omitted.join("; ");
        i18n::format(locale, "projectContext.omittedSections", &[("file", file), ("titles", &titles)])
    };
    format!("{}\n{note}", excerpt.text)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct GlobalInstructionsEnv {
    pub(super) claude_config_dir: Option<PathBuf>,
    pub(super) codex_home: Option<PathBuf>,
    pub(super) xdg_config_home: Option<PathBuf>,
}

impl GlobalInstructionsEnv {
    pub(super) fn from_process() -> Self {
        Self {
            claude_config_dir: non_empty_env_path("CLAUDE_CONFIG_DIR"),
            codex_home: non_empty_env_path("CODEX_HOME"),
            xdg_config_home: non_empty_env_path("XDG_CONFIG_HOME"),
        }
    }
}

fn non_empty_env_path(key: &str) -> Option<PathBuf> {
    let value = std::env::var_os(key)?;
    let text = value.to_string_lossy();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

pub(super) fn global_instructions(
    home_dir: Option<&Path>,
    protocol: ProviderProtocol,
    provider_id: &str,
    locale: Locale,
) -> Option<String> {
    global_instructions_for_provider(
        home_dir,
        &GlobalInstructionsEnv::from_process(),
        protocol,
        provider_id,
        locale,
    )
}

pub(super) fn global_instructions_for_provider(
    home_dir: Option<&Path>,
    env: &GlobalInstructionsEnv,
    protocol: ProviderProtocol,
    provider_id: &str,
    locale: Locale,
) -> Option<String> {
    let mut candidates = collect_claude_global_paths(home_dir, env);
    candidates.extend(collect_provider_global_paths(
        home_dir,
        env,
        protocol,
        provider_id,
    ));

    let mut seen_paths = HashSet::new();
    let mut seen_contents = HashSet::new();
    let mut sections = Vec::new();

    for path in candidates {
        let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !seen_paths.insert(canonical) {
            continue;
        }
        let raw = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => {
                crate::diagnostics::log_warn!("Não foi possível ler {}: {err}", path.display());
                continue;
            }
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() || !seen_contents.insert(trimmed.to_string()) {
            continue;
        }
        let origin = display_global_origin(&path, home_dir);
        let excerpt = InstructionExcerpt::of(trimmed, GLOBAL_INSTRUCTION_FILE_MAX_CHARS);
        sections.push(format!("[{origin}]\n{}", with_omission_note(&excerpt, &origin, locale)));
    }

    if sections.is_empty() {
        return None;
    }
    let combined = sections.join("\n\n");
    let kept = clip(&combined, GLOBAL_INSTRUCTIONS_MAX_CHARS);
    if kept.len() == combined.len() {
        return Some(combined);
    }
    Some(format!("{kept}\n{}", i18n::text(locale, "projectContext.truncatedGlobal")))
}

fn collect_claude_global_paths(
    home_dir: Option<&Path>,
    env: &GlobalInstructionsEnv,
) -> Vec<PathBuf> {
    let Some(claude_dir) = env
        .claude_config_dir
        .clone()
        .or_else(|| home_dir.map(|home| home.join(".claude")))
    else {
        return Vec::new();
    };
    let mut paths = vec![claude_dir.join("CLAUDE.md")];
    let rules_dir = claude_dir.join("rules");
    let Ok(entries) = std::fs::read_dir(&rules_dir) else {
        return paths;
    };
    let mut rule_files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        })
        .collect();
    rule_files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    paths.extend(rule_files);
    paths
}

fn collect_provider_global_paths(
    home_dir: Option<&Path>,
    env: &GlobalInstructionsEnv,
    protocol: ProviderProtocol,
    provider_id: &str,
) -> Vec<PathBuf> {
    let id = provider_id.trim().to_ascii_lowercase();
    if matches!(
        protocol,
        ProviderProtocol::CodexAppServer | ProviderProtocol::CodexJsonl
    ) || id == "codex"
    {
        return env
            .codex_home
            .clone()
            .or_else(|| home_dir.map(|home| home.join(".codex")))
            .map(|dir| vec![dir.join("AGENTS.md")])
            .unwrap_or_default();
    }
    if protocol == ProviderProtocol::OpenCodeJson || id == "opencode" {
        return env
            .xdg_config_home
            .clone()
            .or_else(|| home_dir.map(|home| home.join(".config")))
            .map(|dir| vec![dir.join("opencode").join("AGENTS.md")])
            .unwrap_or_default();
    }
    if protocol == ProviderProtocol::AntigravityStream
        || matches!(id.as_str(), "antigravity" | "gemini-cli" | "gemini")
    {
        return home_dir
            .map(|home| vec![home.join(".gemini").join("GEMINI.md")])
            .unwrap_or_default();
    }
    Vec::new()
}

fn display_global_origin(path: &Path, home_dir: Option<&Path>) -> String {
    if let Some(home) = home_dir {
        if let Ok(rel) = path.strip_prefix(home) {
            let normalized = rel.to_string_lossy().replace('\\', "/");
            return format!("~/{normalized}");
        }
    }
    path.display().to_string()
}
