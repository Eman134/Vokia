use std::collections::BTreeMap;

use super::super::config::ProviderConfig;
use super::super::effort::ReasoningEffortSpec;
use super::super::model::{AuthFlowKind, EffortMode, ModelDiscoveryConfig, ModelGroupingMode, ModelTiers, ProviderAuthFlowSpec, ProviderAuthProbe, ProviderEnvPreset, ProviderLogoutSpec, ProviderProtocol, ToolTransport};
use super::{default_auth_diagnostics, default_model_unavailable_patterns, default_rate_limit_patterns, vec_str};

pub(super) fn codex() -> ProviderConfig {
    let mut codex_effort_map = BTreeMap::new();
    codex_effort_map.insert("max".to_string(), "xhigh".to_string());

    ProviderConfig {
        id: "codex".to_string(),
        label: "Codex".to_string(),
        enabled: true,
        disabled_reason: None,
        protocol: ProviderProtocol::CodexAppServer,
        default_command: "codex".to_string(),
        default_model: "gpt-6-luna".to_string(),
        models: vec_str(&["gpt-6-luna", "gpt-5.6-terra", "gpt-5.6-luna"]),
        free_models: Vec::new(),
        tiers: ModelTiers {
            basic: "gpt-5.6-luna".to_string(),
            intermediate: "gpt-5.6-terra".to_string(),
            advanced: "gpt-6-luna".to_string(),
        },
        supports_mcp: true,
        tool_transport: Some(ToolTransport::McpNative),
        has_native_web_search: true,
        supports_sandbox: true,
        reserved_flags: vec_str(&[
            "--json",
            "-m",
            "--model",
            "-s",
            "--sandbox",
            "-C",
            "--cd",
            "--add-dir",
            "--dangerously-bypass-approvals-and-sandbox",
            "-c",
            "--config",
            "--approve-for-me",
        ]),
        rate_limit_patterns: default_rate_limit_patterns(),
        model_unavailable_patterns: default_model_unavailable_patterns(),
        discovery: Some(ModelDiscoveryConfig {
            args: Vec::new(),
            json_path: None,
            cache_file: Some(".codex/models_cache.json".to_string()),
        }),
        generic: None,
        model_grouping: ModelGroupingMode::Flat,
        effort: Some(ReasoningEffortSpec {
            levels: vec_str(&["low", "medium", "high", "max"]),
            default_level: Some("medium".to_string()),
            mode: EffortMode::Flag,
            suffix_separator: None,
            flag_args: vec_str(&["-c", "model_reasoning_effort=\"{effort}\""]),
            value_map: codex_effort_map,
            apply_to_all_models: true,
            model_rules: Vec::new(),
        }),
        auth_probe: Some(ProviderAuthProbe {
            env_vars: vec_str(&["OPENAI_API_KEY", "CODEX_API_KEY"]),
            credential_files: vec_str(&[".codex/auth.json", ".codex/credentials.json"]),
            free_without_login: false,
        }),
        auth_flows: vec![
            ProviderAuthFlowSpec {
                id: "browser".to_string(),
                kind: AuthFlowKind::Browser,
                label: "Entrar no navegador".to_string(),
                description: Some("Login oficial ChatGPT / OpenAI via navegador.".to_string()),
                command_args: vec_str(&["login"]),
                env_var: None,
                sensitive: false,
                supports_app_server_rpc: true,
            },
            ProviderAuthFlowSpec {
                id: "device-code".to_string(),
                kind: AuthFlowKind::DeviceCode,
                label: "Código de dispositivo (device code)".to_string(),
                description: Some("Exibe link e código curto para autorizar em outro dispositivo.".to_string()),
                command_args: vec_str(&["login", "--device-auth"]),
                env_var: None,
                sensitive: false,
                supports_app_server_rpc: false,
            },
            ProviderAuthFlowSpec {
                id: "api-key".to_string(),
                kind: AuthFlowKind::ApiKey,
                label: "Chave de API (OPENAI_API_KEY)".to_string(),
                description: Some("Salva no cofre seguro do SO sem expor ao frontend.".to_string()),
                command_args: Vec::new(),
                env_var: Some("OPENAI_API_KEY".to_string()),
                sensitive: true,
                supports_app_server_rpc: false,
            },
        ],
        logout: Some(ProviderLogoutSpec {
            command_args: vec_str(&["logout"]),
            shares_terminal_login: true,
            warning: Some("Esta CLI compartilha o login do seu terminal. Desconectar encerrará a sessão do Codex no terminal.".to_string()),
            clear_env_vars: vec_str(&["OPENAI_API_KEY", "CODEX_API_KEY"]),
        }),
        env_presets: vec![
            ProviderEnvPreset {
                key: "OPENAI_BASE_URL".to_string(),
                label: "Base URL / Gateway OpenAI".to_string(),
                placeholder: Some("https://api.openai.com/v1".to_string()),
                sensitive: false,
                description: Some("Endpoint compatível opcional para gateway.".to_string()),
            },
            ProviderEnvPreset {
                key: "OPENAI_API_KEY".to_string(),
                label: "Chave de API OpenAI".to_string(),
                placeholder: Some("sk-...".to_string()),
                sensitive: true,
                description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
            },
        ],
        auth_diagnostics: Some(default_auth_diagnostics()),
        install_hint: Some("npm install -g @openai/codex".to_string()),
        connect_hint: Some("codex login".to_string()),
        badge_code: Some("CX".to_string()),
        display_order: Some(2),
        builtin_seed: true,
    }
}
