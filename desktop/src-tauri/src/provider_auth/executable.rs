use std::path::{Path, PathBuf};

use super::model::{ExecutableSource, ResolvedExecutable};
use super::texts::format;
#[cfg(not(windows))]
use super::version_managers::version_manager_dirs;
use crate::i18n::{self, Locale};

fn explicit(program: PathBuf, base_args: Vec<String>) -> ResolvedExecutable {
    ResolvedExecutable {
        program,
        base_args,
        source: ExecutableSource::Explicit,
    }
}

pub fn resolve_provider_executable(
    locale: Locale,
    command: &str,
) -> Result<ResolvedExecutable, String> {
    let trimmed = command.trim();
    let direct_path = Path::new(trimmed);
    if direct_path.is_file() {
        return Ok(explicit(direct_path.to_path_buf(), Vec::new()));
    }
    let tokens = shlex::split(trimmed)
        .ok_or_else(|| i18n::text(locale, "providers.invalidCommandQuotes").to_string())?;
    let Some((program, rest)) = tokens.split_first() else {
        return Err(i18n::text(locale, "providers.emptyCommand").to_string());
    };
    let base_args = rest.to_vec();

    let prog_path = Path::new(program);
    if prog_path.is_absolute() || program.contains('/') || program.contains('\\') {
        if prog_path.is_file() {
            return Ok(explicit(prog_path.to_path_buf(), base_args));
        }
        return Err(format(
            locale,
            "executableNotAtPath",
            &[("program", program)],
        ));
    }
    if let Ok(found) = which::which(program) {
        return Ok(ResolvedExecutable {
            program: found,
            base_args,
            source: ExecutableSource::Path,
        });
    }
    let known = known_cli_dirs()
        .into_iter()
        .flat_map(|dir| executable_candidates(&dir, program))
        .find(|candidate| candidate.is_file());
    match known {
        Some(candidate) => Ok(ResolvedExecutable {
            program: candidate,
            base_args,
            source: ExecutableSource::KnownDir,
        }),
        None => Err(format(
            locale,
            "executableNotFound",
            &[("program", program)],
        )),
    }
}

fn known_cli_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    if let Some(h) = &home {
        dirs.push(h.join(".local").join("bin"));
        dirs.push(h.join(".npm-global").join("bin"));
        dirs.push(h.join(".bun").join("bin"));
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            dirs.push(appdata.join("npm"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            dirs.push(local.join("Programs"));
        }
    }
    #[cfg(not(windows))]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        if let Some(h) = &home {
            dirs.extend(version_manager_dirs(h, |name| std::env::var_os(name)));
        }
    }
    dirs
}

/// Acrescenta ao `PATH` os diretórios conhecidos das CLIs: os turnos resolvem pelo `PATH` e os shims
/// `#!/usr/bin/env node` precisam achar o `node`. Só pode ser chamada antes de existirem outras threads.
#[cfg(not(windows))]
pub fn extend_search_path() {
    let current = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<PathBuf> = std::env::split_paths(&current).collect();
    for dir in known_cli_dirs() {
        if dir.is_dir() && !paths.contains(&dir) {
            paths.push(dir);
        }
    }
    match std::env::join_paths(paths) {
        Ok(joined) => std::env::set_var("PATH", joined),
        Err(error) => crate::diagnostics::log_warn!("[providers] PATH não pôde ser estendido: {error}"),
    }
}

fn executable_candidates(dir: &Path, program: &str) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        vec![
            dir.join(format!("{program}.exe")),
            dir.join(format!("{program}.cmd")),
            dir.join(format!("{program}.bat")),
            dir.join(program),
        ]
    }
    #[cfg(not(windows))]
    {
        vec![dir.join(program)]
    }
}

pub(crate) fn user_path(raw: &str) -> Option<PathBuf> {
    let candidate = PathBuf::from(raw);
    if candidate.is_absolute() {
        return Some(candidate);
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(candidate))
}
