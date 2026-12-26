use super::{resolve_provider_command, resolve_provider_command_with_mode, resolve_shell_command};
use crate::pty::command_builder::PtySessionMode;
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
