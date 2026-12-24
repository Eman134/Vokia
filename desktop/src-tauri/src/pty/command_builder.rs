use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use portable_pty::CommandBuilder;

use super::session_resume::PtySessionDriver;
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

#[allow(dead_code)]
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

    #[test]
    fn builds_fresh_claude_and_gemini_with_preassigned_session_id_hidden_from_display() {
        let registry = ProviderRegistry::seeded();
        let claude = registry.get("claude").unwrap();
        let sid = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let resolved = resolve_provider_command_with_mode(
            &claude,
            Some("sonnet"),
            Some("high"),
            None,
            PtySessionMode::Fresh {
                assigned_session_id: Some(sid),
            },
        );
        assert_eq!(
            resolved.args,
            vec!["--model", "sonnet", "--effort", "high", "--session-id", sid]
        );
        assert_eq!(resolved.display_command, "claude --model sonnet --effort high");
        assert_eq!(resolved.cli_session_id.as_deref(), Some(sid));
        assert!(!resolved.resumed);

        let gemini = registry.get("gemini-cli").unwrap();
        let resolved_gem = resolve_provider_command_with_mode(
            &gemini,
            Some("gemini-2.5-pro"),
            None,
            None,
            PtySessionMode::Fresh {
                assigned_session_id: Some(sid),
            },
        );
        assert_eq!(
            resolved_gem.args,
            vec!["--model", "gemini-2.5-pro", "--session-id", sid]
        );
        assert_eq!(resolved_gem.cli_session_id.as_deref(), Some(sid));
        assert!(!resolved_gem.resumed);
    }

    #[test]
    fn builds_resume_commands_for_all_builtin_providers() {
        let registry = ProviderRegistry::seeded();
        let sid = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

        let claude = registry.get("claude").unwrap();
        let c_res = resolve_provider_command_with_mode(
            &claude,
            Some("opus"),
            None,
            None,
            PtySessionMode::Resume { session_id: sid },
        );
        assert_eq!(c_res.args, vec!["--model", "opus", "--resume", sid]);
        assert!(c_res.resumed);

        let codex = registry.get("codex").unwrap();
        let x_res = resolve_provider_command_with_mode(
            &codex,
            Some("gpt-6-luna"),
            Some("high"),
            None,
            PtySessionMode::Resume { session_id: sid },
        );
        assert_eq!(
            x_res.args,
            vec![
                "resume",
                "-m",
                "gpt-6-luna",
                "-c",
                "model_reasoning_effort=\"high\"",
                sid
            ]
        );
        assert!(x_res.resumed);

        let opencode = registry.get("opencode").unwrap();
        let o_res = resolve_provider_command_with_mode(
            &opencode,
            Some("openai/gpt-6-astra"),
            None,
            None,
            PtySessionMode::Resume {
                session_id: "ses_123",
            },
        );
        assert_eq!(
            o_res.args,
            vec!["-m", "openai/gpt-6-astra", "-s", "ses_123"]
        );
        assert!(o_res.resumed);

        let agy = registry.get("antigravity").unwrap();
        let a_res = resolve_provider_command_with_mode(
            &agy,
            Some("gemini-4-hydrogen-medium"),
            None,
            None,
            PtySessionMode::Resume { session_id: sid },
        );
        assert_eq!(
            a_res.args,
            vec!["--model", "gemini-4-hydrogen-medium", "--resume", sid]
        );
        assert!(a_res.resumed);

        let gemini = registry.get("gemini-cli").unwrap();
        let g_res = resolve_provider_command_with_mode(
            &gemini,
            Some("gemini-2.5-pro"),
            None,
            None,
            PtySessionMode::Resume { session_id: sid },
        );
        assert_eq!(
            g_res.args,
            vec!["--model", "gemini-2.5-pro", "--resume", sid]
        );
        assert!(g_res.resumed);
    }

    #[test]
    fn resume_skips_initial_context_injection() {
        let registry = ProviderRegistry::seeded();
        let claude = registry.get("claude").unwrap();
        let sid = "11111111-2222-3333-4444-555555555555";
        let resolved = resolve_provider_command_with_mode(
            &claude,
            Some("opus"),
            None,
            Some("Projetos: Vokia (#1): C:/Vokia"),
            PtySessionMode::Resume { session_id: sid },
        );
        assert!(resolved.resumed);
        assert_eq!(resolved.args, vec!["--model", "opus", "--resume", sid]);
    }
}
