use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::batch_syntax::{
    expand_dp0_string, extract_invocation_segment, resolve_shim_path, tokenize_batch_line,
};

#[cfg(windows)]
const MAX_SHIM_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDirectCommand {
    pub program: PathBuf,
    pub prefix_args: Vec<String>,
}

impl ResolvedDirectCommand {
    fn direct(program: PathBuf) -> Self {
        Self {
            program,
            prefix_args: Vec::new(),
        }
    }
}

/// Resolve um programa para execução direta, evitando shims `.cmd`/`.bat` no Windows.
pub fn resolve_direct_executable(program: &Path) -> ResolvedDirectCommand {
    #[cfg(not(windows))]
    {
        ResolvedDirectCommand::direct(program.to_path_buf())
    }

    #[cfg(windows)]
    {
        let resolved = if program.extension().is_none() {
            which::which(program).unwrap_or_else(|_| program.to_path_buf())
        } else {
            program.to_path_buf()
        };

        if !is_batch_extension(&resolved) {
            return ResolvedDirectCommand::direct(resolved);
        }

        let sibling_exe = resolved.with_extension("exe");
        if sibling_exe.is_file() {
            return ResolvedDirectCommand::direct(sibling_exe);
        }

        if let Some(content) = read_shim_capped(&resolved) {
            if let Some(shim_dir) = resolved.parent() {
                if let Some(parsed) = parse_cmd_shim(shim_dir, &content) {
                    return parsed;
                }
            }
        }

        ResolvedDirectCommand::direct(resolved)
    }
}

#[cfg(windows)]
fn is_batch_extension(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
}

#[cfg(windows)]
fn read_shim_capped(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_SHIM_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// Analisa o conteúdo de um shim `.cmd`/`.bat` (npm, pnpm, yarn ou wrapper `.exe`)
/// retornando o executável real e argumentos prefixados quando seguro e verificável em disco.
pub fn parse_cmd_shim(shim_dir: &Path, content: &str) -> Option<ResolvedDirectCommand> {
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with('@') && line.to_ascii_lowercase().starts_with("@echo")
        {
            continue;
        }
        let Some(cmd_segment) = extract_invocation_segment(line) else {
            continue;
        };
        let tokens = tokenize_batch_line(cmd_segment)?;
        if tokens.is_empty() {
            continue;
        }

        let last = tokens.last()?;
        if last != "%*" {
            continue;
        }
        let body = &tokens[..tokens.len() - 1];
        if body.is_empty() {
            continue;
        }

        // Rejeita expansões de batch dinâmicas que não podemos avaliar com segurança.
        if body
            .iter()
            .any(|t| t.contains("%1") || t.contains("%~1") || t.contains('!'))
        {
            return None;
        }

        let prog_token = &body[0];
        let rest = &body[1..];

        if is_node_prog_token(prog_token) {
            if let Some(resolved) = resolve_node_shim(shim_dir, prog_token, rest) {
                return Some(resolved);
            }
            continue;
        }

        if let Some(exe_path) = resolve_shim_path(shim_dir, prog_token) {
            if exe_path
                .extension()
                .and_then(OsStr::to_str)
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                && exe_path.is_file()
            {
                let prefix_args = rest
                    .iter()
                    .map(|arg| expand_dp0_string(shim_dir, arg))
                    .collect();
                return Some(ResolvedDirectCommand {
                    program: exe_path,
                    prefix_args,
                });
            }
        }
    }

    None
}

fn is_node_prog_token(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    lower == "%_prog%"
        || lower == "node"
        || lower == "node.exe"
        || lower.ends_with("\\node.exe")
        || lower.ends_with("/node.exe")
}

fn resolve_node_shim(
    shim_dir: &Path,
    prog_token: &str,
    rest: &[String],
) -> Option<ResolvedDirectCommand> {
    if rest.is_empty() {
        return None;
    }

    let script_idx = rest.iter().position(|arg| is_js_script_arg(arg))?;
    let script_path = resolve_shim_path(shim_dir, &rest[script_idx])?;
    if !script_path.is_file() {
        return None;
    }

    let node_exe = resolve_node_executable(shim_dir, prog_token)?;

    let mut prefix_args = Vec::with_capacity(rest.len());
    for (idx, arg) in rest.iter().enumerate() {
        if idx == script_idx {
            prefix_args.push(script_path.to_string_lossy().into_owned());
        } else {
            prefix_args.push(expand_dp0_string(shim_dir, arg));
        }
    }

    Some(ResolvedDirectCommand {
        program: node_exe,
        prefix_args,
    })
}

fn resolve_node_executable(shim_dir: &Path, prog_token: &str) -> Option<PathBuf> {
    if prog_token.to_ascii_lowercase().contains("dp0") {
        if let Some(local_node) = resolve_shim_path(shim_dir, prog_token) {
            if local_node.is_file() {
                return Some(local_node);
            }
        }
    }

    let local_node = shim_dir.join("node.exe");
    if local_node.is_file() {
        return Some(local_node);
    }

    which::which("node").ok()
}

fn is_js_script_arg(arg: &str) -> bool {
    let lower = arg.to_ascii_lowercase();
    lower.ends_with(".js") || lower.ends_with(".mjs") || lower.ends_with(".cjs")
}
