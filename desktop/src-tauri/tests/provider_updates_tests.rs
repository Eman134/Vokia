use super::{build_update_plan, is_newer_version, parse_semver};
use crate::providers::ProviderRegistry;

#[test]
fn parses_semver_from_cli_outputs() {
    assert_eq!(parse_semver("codex-cli 0.174.0"), Some((0, 174, 0)));
    assert_eq!(parse_semver("2.1.347 (Claude Code)"), Some((2, 1, 347)));
    assert_eq!(parse_semver("v1.19.6"), Some((1, 19, 6)));
    assert_eq!(parse_semver("0.70.0"), Some((0, 70, 0)));
    assert_eq!(parse_semver("no-version"), None);
}

#[test]
fn compares_versions_correctly() {
    assert!(is_newer_version("0.174.0", "0.175.0"));
    assert!(is_newer_version("2.1.346 (Claude Code)", "2.1.347"));
    assert!(!is_newer_version("2.1.347", "2.1.347"));
    assert!(!is_newer_version("2.1.347", "2.1.346"));
}

#[test]
fn detects_npm_and_native_update_plans() {
    let reg = ProviderRegistry::seeded();
    let claude = reg.get("claude").unwrap();
    let native_claude = build_update_plan(&claude, Some("C:\\Users\\me\\.local\\bin\\claude.exe")).unwrap();
    assert_eq!(native_claude.display_command, "claude update");

    let npm_claude = build_update_plan(&claude, Some("C:\\Users\\me\\AppData\\Roaming\\npm\\claude.ps1")).unwrap();
    assert_eq!(npm_claude.display_command, "npm install -g @anthropic-ai/claude-code@latest");

    let codex = reg.get("codex").unwrap();
    let npm_codex = build_update_plan(&codex, Some("/usr/local/lib/node_modules/@openai/codex/bin/codex.js")).unwrap();
    assert_eq!(npm_codex.display_command, "npm install -g @openai/codex@latest");

    let native_codex = build_update_plan(&codex, Some("C:\\Users\\me\\AppData\\Local\\Programs\\OpenAI\\Codex\\bin\\codex.exe")).unwrap();
    assert_eq!(native_codex.display_command, "codex update");
}
