use std::collections::BTreeMap;
use std::path::Path;

use portable_pty::CommandBuilder;

use crate::provider_env;
use crate::providers::{ProviderConfig, ProviderProtocol};

pub const SHELL_PROVIDER_ID: &str = "shell";
const CLAUDE_APPEND_SYSTEM_PROMPT_FLAG: &str = "--append-system-prompt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedPtyCommand {
    pub program: String,
    pub args: Vec<String>,
    pub display_command: String,
    pub provider_label: String,
    pub model_label: String,
    pub env: BTreeMap<String, String>,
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
    }
}

pub fn resolve_provider_command(
    provider: &ProviderConfig,
    model: Option<&str>,
    effort: Option<&str>,
    initial_context: Option<&str>,
) -> ResolvedPtyCommand {
    let raw_cmd = provider.default_command.trim();
    let tokens = shlex::split(raw_cmd).unwrap_or_else(|| vec![raw_cmd.to_string()]);
    let program = tokens
        .first()
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| provider.id.clone());
    let mut args: Vec<String> = tokens.into_iter().skip(1).collect();

    let chosen_model = model
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or(provider.default_model.trim());
    let resolved_model = provider.resolve_model_with_effort(chosen_model, effort);

    if !resolved_model.is_empty() {
        match provider.protocol {
            ProviderProtocol::ClaudeLive => {
                args.push("--model".to_string());
                args.push(resolved_model.clone());
            }
            ProviderProtocol::CodexAppServer | ProviderProtocol::CodexJsonl => {
                args.push("-m".to_string());
                args.push(resolved_model.clone());
            }
            ProviderProtocol::OpenCodeJson => {
                args.push("-m".to_string());
                args.push(resolved_model.clone());
            }
            ProviderProtocol::Acp => {
                if provider.id == "opencode" {
                    args.push("-m".to_string());
                    args.push(resolved_model.clone());
                } else {
                    args.push("--model".to_string());
                    args.push(resolved_model.clone());
                }
            }
            ProviderProtocol::AntigravityStream => {
                args.push("--model".to_string());
                args.push(resolved_model.clone());
            }
            ProviderProtocol::GenericCli => {
                let flag = provider
                    .generic
                    .as_ref()
                    .and_then(|g| g.model_flag.as_deref())
                    .unwrap_or("--model");
                args.push(flag.to_string());
                args.push(resolved_model.clone());
            }
        }
    }

    let effort_args = provider.resolve_effort_args(chosen_model, effort);
    args.extend(effort_args);

    let display_command = if args.is_empty() {
        program.clone()
    } else {
        format!("{program} {}", args.join(" "))
    };

    // Só o Claude aceita contexto extra no modo interativo; fica fora do display para não poluir o cabeçalho.
    if let Some(context) = initial_context.map(str::trim).filter(|c| !c.is_empty()) {
        if provider.protocol == ProviderProtocol::ClaudeLive {
            args.push(CLAUDE_APPEND_SYSTEM_PROMPT_FLAG.to_string());
            args.push(context.to_string());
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
mod tests {
    use super::*;
    use crate::providers::ProviderRegistry;

    #[test]
    fn builds_claude_interactive_command() {
        let registry = ProviderRegistry::seeded();
        let claude = registry.get("claude").unwrap();
        let resolved = resolve_provider_command(&claude, Some("sonnet"), Some("high"), None);
        assert_eq!(resolved.program, "claude");
        assert_eq!(resolved.args, vec!["--model", "sonnet", "--effort", "high"]);
        assert_eq!(resolved.display_command, "claude --model sonnet --effort high");
    }

    #[test]
    fn appends_initial_context_to_claude_without_showing_it() {
        let registry = ProviderRegistry::seeded();
        let claude = registry.get("claude").unwrap();
        let resolved =
            resolve_provider_command(&claude, Some("opus"), None, Some("Projetos: Vokia (#1): C:/Vokia"));
        assert_eq!(
            resolved.args,
            vec!["--model", "opus", "--append-system-prompt", "Projetos: Vokia (#1): C:/Vokia"]
        );
        assert_eq!(resolved.display_command, "claude --model opus");
    }

    #[test]
    fn ignores_blank_initial_context() {
        let registry = ProviderRegistry::seeded();
        let claude = registry.get("claude").unwrap();
        let resolved = resolve_provider_command(&claude, Some("opus"), None, Some("  "));
        assert_eq!(resolved.args, vec!["--model", "opus"]);
    }

    #[test]
    fn skips_initial_context_for_providers_without_interactive_flag() {
        let registry = ProviderRegistry::seeded();
        let codex = registry.get("codex").unwrap();
        let resolved = resolve_provider_command(&codex, Some("gpt-6-luna"), None, Some("Projetos"));
        assert_eq!(resolved.args, vec!["-m", "gpt-6-luna"]);
    }

    #[test]
    fn builds_codex_interactive_command() {
        let registry = ProviderRegistry::seeded();
        let codex = registry.get("codex").unwrap();
        let resolved = resolve_provider_command(&codex, Some("gpt-6-luna"), None, None);
        assert_eq!(resolved.program, "codex");
        assert_eq!(resolved.args, vec!["-m", "gpt-6-luna"]);
    }

    #[test]
    fn builds_antigravity_interactive_command() {
        let registry = ProviderRegistry::seeded();
        let agy = registry.get("antigravity").unwrap();
        let resolved = resolve_provider_command(&agy, Some("gemini-4-neon-medium"), None, None);
        assert_eq!(resolved.program, "agy");
        assert_eq!(resolved.args, vec!["--model", "gemini-4-neon-medium"]);
    }

    #[test]
    fn builds_shell_command() {
        let resolved = resolve_shell_command();
        assert!(!resolved.program.is_empty());
        assert!(resolved.args.is_empty());
    }
}
