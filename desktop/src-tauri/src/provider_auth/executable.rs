use std::path::{Path, PathBuf};

use super::model::{ExecutableSource, ResolvedExecutable};
use super::texts::format;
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
    }
    dirs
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
