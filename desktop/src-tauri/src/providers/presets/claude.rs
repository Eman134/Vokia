use std::collections::BTreeMap;

use super::super::config::ProviderConfig;
use super::super::effort::ReasoningEffortSpec;
use super::super::model::{AuthFlowKind, EffortMode, ModelEffortRule, ModelGroupingMode, ModelTiers, ProviderAuthFlowSpec, ProviderAuthProbe, ProviderEnvPreset, ProviderLogoutSpec, ProviderProtocol, ToolTransport};
use super::{default_auth_diagnostics, default_model_unavailable_patterns, default_rate_limit_patterns, vec_str};

pub(super) fn claude() -> ProviderConfig {
    ProviderConfig {
        id: "claude".to_string(),
        label: "Claude Code".to_string(),
        enabled: true,
        disabled_reason: None,
        protocol: ProviderProtocol::ClaudeLive,
        default_command: "claude".to_string(),
        default_model: "haiku".to_string(),
        models: vec_str(&["haiku", "sonnet", "opus"]),
        free_models: Vec::new(),
        tiers: ModelTiers {
            basic: "haiku".to_string(),
            intermediate: "sonnet".to_string(),
            advanced: "opus".to_string(),
        },
        supports_mcp: true,
        tool_transport: Some(ToolTransport::McpNative),
        has_native_web_search: true,
        supports_sandbox: true,
        reserved_flags: vec_str(&[
            "-p",
            "--output-format",
            "--input-format",
            "--model",
            "--tools",
            "--allowedTools",
            "--mcp-config",
            "--permission-mode",
            "--append-system-prompt",
            "--resume",
        ]),
        rate_limit_patterns: default_rate_limit_patterns(),
        model_unavailable_patterns: default_model_unavailable_patterns(),
        discovery: None,
        generic: None,
        model_grouping: ModelGroupingMode::Flat,
        effort: Some(ReasoningEffortSpec {
            levels: vec_str(&["low", "medium", "high", "max"]),
            default_level: Some("medium".to_string()),
            mode: EffortMode::Flag,
            suffix_separator: None,
            flag_args: vec_str(&["--effort", "{effort}"]),
            value_map: BTreeMap::new(),
            apply_to_all_models: true,
            model_rules: vec![ModelEffortRule {
                pattern: "haiku".to_string(),
                levels: vec_str(&["low", "medium", "high"]),
            }],
        }),
        auth_probe: Some(ProviderAuthProbe {
            env_vars: vec_str(&["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"]),
            credential_files: vec_str(&[
                ".claude/.credentials.json",
                ".claude/credentials.json",
            ]),
            free_without_login: false,
        }),
        auth_flows: vec![
            ProviderAuthFlowSpec {
                id: "browser".to_string(),
                kind: AuthFlowKind::Browser,
                label: "Entrar no navegador".to_string(),
                description: Some("Abre o login OAuth oficial do Claude Code.".to_string()),
                command_args: vec_str(&["auth", "login"]),
                env_var: None,
                sensitive: false,
                supports_app_server_rpc: false,
            },
            ProviderAuthFlowSpec {
                id: "paste-code".to_string(),
                kind: AuthFlowKind::PasteCode,
                label: "Colar código de autenticação".to_string(),
                description: Some("Para sessões headless ou remotas via --claudeai.".to_string()),
                command_args: vec_str(&["auth", "login", "--claudeai"]),
                env_var: None,
                sensitive: false,
                supports_app_server_rpc: false,
            },
            ProviderAuthFlowSpec {
                id: "api-key".to_string(),
                kind: AuthFlowKind::ApiKey,
                label: "Chave de API (ANTHROPIC_API_KEY)".to_string(),
                description: Some("Salva no cofre seguro do SO sem expor ao frontend.".to_string()),
                command_args: Vec::new(),
                env_var: Some("ANTHROPIC_API_KEY".to_string()),
                sensitive: true,
                supports_app_server_rpc: false,
            },
        ],
        logout: Some(ProviderLogoutSpec {
            command_args: vec_str(&["auth", "logout"]),
            shares_terminal_login: true,
            warning: Some("Esta CLI compartilha o login do seu terminal. Desconectar encerrará a sessão no terminal também.".to_string()),
            clear_env_vars: vec_str(&["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"]),
        }),
        env_presets: vec![
            ProviderEnvPreset {
                key: "ANTHROPIC_BASE_URL".to_string(),
                label: "Base URL / Gateway Anthropic".to_string(),
                placeholder: Some("https://api.anthropic.com".to_string()),
                sensitive: false,
                description: Some("Endpoint compatível opcional para proxy ou gateway.".to_string()),
            },
            ProviderEnvPreset {
                key: "ANTHROPIC_API_KEY".to_string(),
                label: "Chave de API Anthropic".to_string(),
                placeholder: Some("sk-ant-...".to_string()),
                sensitive: true,
                description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
            },
        ],
        auth_diagnostics: Some(default_auth_diagnostics()),
        install_hint: Some("npm install -g @anthropic-ai/claude-code".to_string()),
        connect_hint: Some("claude auth login".to_string()),
        badge_code: Some("CC".to_string()),
        display_order: Some(1),
        builtin_seed: true,
    }
}
