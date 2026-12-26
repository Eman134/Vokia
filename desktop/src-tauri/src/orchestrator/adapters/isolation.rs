use std::path::{Path, PathBuf};

use serde_json::Value as Json;
use tokio::process::Command;

use crate::providers::{GenericCliSpec, ProviderConfig, ProviderProtocol, ToolTransport};

use super::acp::flavor::{resolve_flavor, FLAVOR_ANTIGRAVITY, FLAVOR_GEMINI_CLI, FLAVOR_OPENCODE};

// Argumentos que desligam as ferramentas de uma CLI personalizada, em `generic.sandboxArgs`.
pub(crate) const ISOLATED_SANDBOX_KEY: &str = "isolated";

const CODEX_TOOL_FEATURES: [&str; 17] = [
    "shell_tool",
    "unified_exec",
    "code_mode_host",
    "apps",
    "plugins",
    "hooks",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "in_app_browser",
    "image_generation",
    "view_image",
    "multi_agent",
    "multi_agent_v2",
    "tool_suggest",
    "goals",
    "memories",
];
const CODEX_RAN_ITEMS: [&str; 5] =
    ["command_execution", "mcp_tool_call", "web_search", "file_change", "patch_apply"];

const OPENCODE_CONFIG_ENV: &str = "OPENCODE_CONFIG_CONTENT";
const OPENCODE_DENY_ALL: &str = r#"{"permission":{"*":"deny"},"tools":{"*":false}}"#;
// O OpenCode troca a chamada de uma ferramenta que não existe por esta, que não faz nada.
const OPENCODE_INVALID_TOOL: &str = "invalid";

// O agy ignora um curinga solto em `deny`: cada tipo de acesso precisa da própria regra.
const ANTIGRAVITY_DENY_ALL: &str = r#"{"permissions":{"allow":[],"deny":["read_file(*)","write_file(*)","command(*)","read_url(*)","execute_url(*)","mcp(*)"]}}"#;
// Controle interno do turno, sem acesso a arquivo, rede ou terminal.
const ANTIGRAVITY_HARMLESS_TOOLS: [&str; 5] =
    ["update_steps", "manage_subagents", "manage_task", "send_message", "finish"];

const GEMINI_POLICY_DIR: &str = "vokia-isolation";
const GEMINI_POLICY_FILE: &str = "deny-all.toml";
const GEMINI_DENY_ALL: &str = "[[rule]]\ntoolName = \"*\"\ndecision = \"deny\"\npriority = 999\n";
const NONE_SELECTED: &str = "none";

// Um comando de agente configurado para pular aprovações não pode reabrir o que o turno isolado fecha.
const BYPASS_FLAGS: [&str; 5] = [
    "--dangerously-skip-permissions",
    "--dangerously-bypass-approvals-and-sandbox",
    "--full-auto",
    "--yolo",
    "-y",
];

pub(in crate::orchestrator) fn without_bypass(args: Vec<String>) -> Vec<String> {
    args.into_iter().filter(|arg| !BYPASS_FLAGS.contains(&arg.as_str())).collect()
}

// Versão do provedor que roda sem ferramentas; `None` quando não há como garantir isso. É sempre um processo por
// turno: o servidor compartilhado do Codex e as sessões ACP carregam a configuração de quem já estava usando.
pub(in crate::orchestrator) fn isolated_config(provider: &ProviderConfig, model: &str) -> Option<ProviderConfig> {
    let mut config = provider.clone();
    config.tool_transport = Some(ToolTransport::None);
    match provider.protocol {
        ProviderProtocol::ClaudeLive | ProviderProtocol::OpenCodeJson | ProviderProtocol::AntigravityStream => {}
        ProviderProtocol::CodexAppServer | ProviderProtocol::CodexJsonl => {
            config.protocol = ProviderProtocol::CodexJsonl;
        }
        ProviderProtocol::Acp => {
            match resolve_flavor(Some(provider), Path::new(&provider.default_command)).flavor_id() {
                FLAVOR_OPENCODE => config.protocol = ProviderProtocol::OpenCodeJson,
                FLAVOR_ANTIGRAVITY => config.protocol = ProviderProtocol::AntigravityStream,
                FLAVOR_GEMINI_CLI => {
                    config.protocol = ProviderProtocol::GenericCli;
                    config.generic = Some(gemini_spec(&write_gemini_policy().ok()?, model));
                }
                _ => return None,
            }
        }
        ProviderProtocol::GenericCli => {
            let args = provider.generic.as_ref()?.sandbox_args.get(ISOLATED_SANDBOX_KEY)?;
            if args.is_empty() {
                return None;
            }
        }
    }
    Some(config)
}

fn write_gemini_policy() -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(GEMINI_POLICY_DIR);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(GEMINI_POLICY_FILE);
    std::fs::write(&path, GEMINI_DENY_ALL)?;
    Ok(path)
}

fn gemini_spec(policy: &Path, model: &str) -> GenericCliSpec {
    let args = [
        "--skip-trust",
        "--extensions",
        NONE_SELECTED,
        "--allowed-mcp-server-names",
        NONE_SELECTED,
        "--admin-policy",
        &policy.to_string_lossy(),
    ];
    GenericCliSpec {
        prompt_via_stdin: true,
        model_flag: (!model.trim().is_empty()).then(|| "--model".to_string()),
        json_output_args: vec!["--output-format".to_string(), "json".to_string()],
        text_json_paths: vec!["response".to_string()],
        error_json_paths: vec!["error.message".to_string()],
        sandbox_args: [(ISOLATED_SANDBOX_KEY.to_string(), args.map(str::to_string).to_vec())].into(),
        ..GenericCliSpec::default()
    }
}

pub(super) fn lock_codex(command: &mut Command) {
    command.args(["-s", "read-only", "--ephemeral", "--ignore-user-config", "--ignore-rules"]);
    command.args(["-c", "approval_policy=\"never\"", "-c", "web_search=\"disabled\""]);
    for feature in CODEX_TOOL_FEATURES {
        command.args(["-c", &format!("features.{feature}=false")]);
    }
}

pub(super) fn lock_opencode(command: &mut Command) {
    command.env(OPENCODE_CONFIG_ENV, OPENCODE_DENY_ALL);
}

pub(super) fn lock_antigravity(command: &mut Command) {
    command.args(["--sandbox", "--mode", "plan", "--settings", ANTIGRAVITY_DENY_ALL]);
}

// Nome da ferramenta que a CLI rodou apesar da trava (uma versão nova pode trazer outra). Chamada recusada não conta.
pub(super) fn executed_tool(line: &str) -> Option<String> {
    let event: Json = serde_json::from_str(line.trim()).ok()?;
    codex_tool(&event).or_else(|| opencode_tool(&event)).or_else(|| antigravity_tool(&event)).map(str::to_string)
}

fn codex_tool(event: &Json) -> Option<&str> {
    if !matches!(event["type"].as_str()?, "item.started" | "item.completed") {
        return None;
    }
    let refused = matches!(event["item"]["status"].as_str(), Some("failed" | "declined"));
    event["item"]["type"].as_str().filter(|kind| !refused && CODEX_RAN_ITEMS.contains(kind))
}

fn opencode_tool(event: &Json) -> Option<&str> {
    if event["type"] != "tool_use" || event["part"]["state"]["status"] != "completed" {
        return None;
    }
    event["part"]["tool"].as_str().filter(|tool| *tool != OPENCODE_INVALID_TOOL)
}

fn antigravity_tool(event: &Json) -> Option<&str> {
    let step = &event["step_update"];
    if step["step_type"] != "tool" || step["state"] != "DONE" {
        return None;
    }
    step["tool_name"].as_str().filter(|tool| !ANTIGRAVITY_HARMLESS_TOOLS.contains(tool))
}
