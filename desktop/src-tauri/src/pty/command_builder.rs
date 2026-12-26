use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use portable_pty::CommandBuilder;

use super::session_resume::PtySessionDriver;
use crate::i18n::{self, Locale};
use crate::silent_process::build_quota_env;
use crate::provider_env;
use crate::providers::{pty_driver_for, ProviderConfig};

pub const SHELL_PROVIDER_ID: &str = "shell";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PtySessionMode<'a> {
    Fresh {
        assigned_session_id: Option<&'a str>,
    },
    Resume {
        session_id: &'a str,
    },
}

#[derive(Clone)]
pub struct ResolvedPtyCommand {
    pub program: String,
    pub args: Vec<String>,
    pub display_command: String,
    pub provider_label: String,
    pub model_label: String,
    pub env: BTreeMap<String, String>,
    pub session_driver: Option<&'static dyn PtySessionDriver>,
    pub cli_session_id: Option<String>,
    pub resumed: bool,
}

impl fmt::Debug for ResolvedPtyCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedPtyCommand")
            .field("program", &self.program)
            .field("args", &self.args)
            .field("display_command", &self.display_command)
            .field("provider_label", &self.provider_label)
            .field("model_label", &self.model_label)
            .field("session_driver", &self.session_driver.map(|d| d.id()))
            .field("cli_session_id", &self.cli_session_id)
            .field("resumed", &self.resumed)
            .finish()
    }
}

pub fn resolve_shell_command() -> ResolvedPtyCommand {
    #[cfg(windows)]
    let (program, label) = if which::which("pwsh").is_ok() {
        ("pwsh.exe".to_string(), "PowerShell".to_string())
    } else if which::which("powershell").is_ok() {
        ("powershell.exe".to_string(), "Windows PowerShell".to_string())
    } else {
        ("cmd.exe".to_string(), "Command Prompt".to_string())
    };

    #[cfg(not(windows))]
    let (program, label) = {
        let shell = std::env::var("SHELL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "/bin/sh".to_string());
        let name = Path::new(&shell)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("sh")
            .to_string();
        (shell, name)
    };

    ResolvedPtyCommand {
        display_command: program.clone(),
        program,
        args: Vec::new(),
        provider_label: label.clone(),
        model_label: label,
        env: BTreeMap::new(),
        session_driver: None,
        cli_session_id: None,
        resumed: false,
    }
}

pub fn resolve_custom_command(locale: Locale, command: &str) -> Result<ResolvedPtyCommand, String> {
    let tokens = shlex::split(command.trim())
        .ok_or_else(|| i18n::text(locale, "providers.invalidCommandQuotes").to_string())?;
    let Some((program, args)) = tokens.split_first() else {
        return Err(i18n::text(locale, "providers.emptyCommand").to_string());
    };
    Ok(ResolvedPtyCommand {
        display_command: command.trim().to_string(),
        program: program.clone(),
        args: args.to_vec(),
        provider_label: program.clone(),
        model_label: program.clone(),
        env: BTreeMap::new(),
        session_driver: None,
        cli_session_id: None,
        resumed: false,
    })
}

pub fn parse_provider_program(provider: &ProviderConfig) -> (String, Vec<String>) {
    let raw_cmd = provider.default_command.trim();
    let tokens = shlex::split(raw_cmd).unwrap_or_else(|| vec![raw_cmd.to_string()]);
    let program = tokens
        .first()
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| provider.id.clone());
    let args = tokens.into_iter().skip(1).collect();
    (program, args)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn resolve_provider_command(
    provider: &ProviderConfig,
    model: Option<&str>,
    effort: Option<&str>,
    initial_context: Option<&str>,
) -> ResolvedPtyCommand {
    resolve_provider_command_with_mode(
        provider,
        model,
        effort,
        initial_context,
        PtySessionMode::Fresh {
            assigned_session_id: None,
        },
    )
}

pub fn resolve_provider_command_with_mode(
    provider: &ProviderConfig,
    model: Option<&str>,
    effort: Option<&str>,
    initial_context: Option<&str>,
    mode: PtySessionMode<'_>,
) -> ResolvedPtyCommand {
    let (program, _) = parse_provider_program(provider);
    let driver = pty_driver_for(provider, &program);
    resolve_provider_command_with_driver(provider, driver, model, effort, initial_context, mode)
}

pub fn resolve_provider_command_with_driver(
    provider: &ProviderConfig,
    driver: &'static dyn PtySessionDriver,
    model: Option<&str>,
    effort: Option<&str>,
    initial_context: Option<&str>,
    mode: PtySessionMode<'_>,
) -> ResolvedPtyCommand {
    let (program, mut args) = parse_provider_program(provider);

    let chosen_model = model
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or(provider.default_model.trim());
    let resolved_model = provider.resolve_model_with_effort(chosen_model, effort);

    if !resolved_model.is_empty() {
        let custom_flag = provider.generic.as_ref().and_then(|g| g.model_flag.as_deref());
        args.push(driver.model_flag(custom_flag).to_string());
        args.push(resolved_model.clone());
    }

    let effort_args = provider.resolve_effort_args(chosen_model, effort);
    args.extend(effort_args);

    let mut cli_session_id: Option<String> = None;
    let mut resumed = false;

    if let PtySessionMode::Resume { session_id } = mode {
        let trimmed_id = session_id.trim();
        if !trimmed_id.is_empty()
            && driver.supports_session_resume()
            && driver.apply_resume_args(&mut args, trimmed_id)
        {
            cli_session_id = Some(trimmed_id.to_string());
            resumed = true;
        }
    }

    let display_command = if args.is_empty() {
        program.clone()
    } else {
        format!("{program} {}", args.join(" "))
    };

    if let PtySessionMode::Fresh {
        assigned_session_id: Some(id),
    } = mode
    {
        let trimmed_id = id.trim();
        if !trimmed_id.is_empty()
            && driver.supports_preassigned_session_id()
            && driver.apply_fresh_session_id(&mut args, trimmed_id)
        {
            cli_session_id = Some(trimmed_id.to_string());
        }
    }

    // Contexto inicial fica fora do display_command para não poluir o cabeçalho do painel;
    // ao retomar sessão existente, o contexto inicial já foi enviado na abertura.
    if !resumed {
        if let Some(context) = initial_context.map(str::trim).filter(|c| !c.is_empty()) {
            driver.append_initial_context(&mut args, context);
        }
    }

    let env = provider_env::global_provider_env_map(&provider.id);

    ResolvedPtyCommand {
        program,
        args,
        display_command,
        provider_label: provider.label.clone(),
        model_label: if resolved_model.is_empty() {
            provider.label.clone()
        } else {
            resolved_model
        },
        env,
        session_driver: Some(driver),
        cli_session_id,
        resumed,
    }
}

pub fn build_pty_command(resolved: &ResolvedPtyCommand, cwd: Option<&Path>) -> CommandBuilder {
    let mut cmd = build_platform_command(&resolved.program, &resolved.args);
    if let Some(dir) = cwd {
        if dir.exists() {
            cmd.cwd(dir);
        }
    }
    cmd.env_remove("NO_COLOR");
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("CLICOLOR", "1");
    if let Some((key, value)) = build_quota_env() {
        cmd.env(key, value);
    }
    for (key, value) in &resolved.env {
        cmd.env(key, value);
    }
    cmd
}

#[cfg(windows)]
fn build_platform_command(program: &str, args: &[String]) -> CommandBuilder {
    let resolved_path = which::which(program).ok();
    let ext = resolved_path
        .as_ref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    match ext.as_deref() {
        Some("cmd") | Some("bat") => {
            if let Some(path) = resolved_path.as_ref() {
                let direct = crate::silent_process::resolve_direct_executable(path);
                let direct_ext = direct
                    .program
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase());
                if !matches!(direct_ext.as_deref(), Some("cmd") | Some("bat")) {
                    let mut cmd = CommandBuilder::new(direct.program.to_string_lossy().to_string());
                    for prefix_arg in &direct.prefix_args {
                        cmd.arg(prefix_arg);
                    }
                    for arg in args {
                        cmd.arg(arg);
                    }
                    return cmd;
                }
            }
            let mut cmd = CommandBuilder::new("cmd.exe");
            cmd.arg("/C");
            if let Some(path) = resolved_path {
                cmd.arg(path.to_string_lossy().to_string());
            } else {
                cmd.arg(program);
            }
            for arg in args {
                cmd.arg(arg);
            }
            cmd
        }
        Some("ps1") => {
            let shell = if which::which("pwsh").is_ok() {
                "pwsh.exe"
            } else {
                "powershell.exe"
            };
            let mut cmd = CommandBuilder::new(shell);
            cmd.arg("-NoLogo");
            cmd.arg("-ExecutionPolicy");
            cmd.arg("Bypass");
            cmd.arg("-File");
            if let Some(path) = resolved_path {
                cmd.arg(path.to_string_lossy().to_string());
            } else {
                cmd.arg(program);
            }
            for arg in args {
                cmd.arg(arg);
            }
            cmd
        }
        _ => {
            let mut cmd = match resolved_path {
                Some(path) => CommandBuilder::new(path.to_string_lossy().to_string()),
                None => CommandBuilder::new(program),
            };
            for arg in args {
                cmd.arg(arg);
            }
            cmd
        }
    }
}

#[cfg(not(windows))]
fn build_platform_command(program: &str, args: &[String]) -> CommandBuilder {
    let mut cmd = match which::which(program).ok() {
        Some(path) => CommandBuilder::new(path.to_string_lossy().to_string()),
        None => CommandBuilder::new(program),
    };
    for arg in args {
        cmd.arg(arg);
    }
    cmd
}

#[cfg(test)]
#[path = "../../tests/pty_command_builder_tests.rs"]
mod tests;
