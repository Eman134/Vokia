use std::collections::BTreeMap;

use super::super::config::ProviderConfig;
use super::super::effort::ReasoningEffortSpec;
use super::super::model::{AuthFlowKind, EffortMode, ModelDiscoveryConfig, ModelGroupingMode, ModelTiers, ProviderAuthFlowSpec, ProviderAuthProbe, ProviderEnvPreset, ProviderLogoutSpec, ProviderProtocol, ToolTransport};
use super::{default_auth_diagnostics, default_model_unavailable_patterns, default_rate_limit_patterns, vec_str};

pub(super) fn opencode() -> ProviderConfig {
    ProviderConfig {
        id: "opencode".to_string(),
        label: "OpenCode".to_string(),
        enabled: true,
        disabled_reason: None,
        protocol: ProviderProtocol::Acp,
        default_command: "opencode".to_string(),
        default_model: "openai/gpt-6-astra".to_string(),
        models: vec_str(&[
            "opencode/big-pickle",
            "openai/gpt-6-astra",
            "openai/gpt-5.6-luna",
            "openai/gpt-5.4-mini",
        ]),
        free_models: vec_str(&["opencode/big-pickle"]),
        tiers: ModelTiers {
            basic: "openai/gpt-5.4-mini".to_string(),
            intermediate: "openai/gpt-5.6-luna".to_string(),
            advanced: "openai/gpt-6-astra".to_string(),
        },
        supports_mcp: true,
        tool_transport: Some(ToolTransport::McpNative),
        has_native_web_search: false,
        supports_sandbox: true,
        reserved_flags: vec_str(&[
            "--pure",
            "--format",
            "-m",
            "--model",
            "--dir",
            "--auto",
            "-s",
            "--session",
            "-c",
            "--continue",
        ]),
        rate_limit_patterns: default_rate_limit_patterns(),
        model_unavailable_patterns: default_model_unavailable_patterns(),
        discovery: Some(ModelDiscoveryConfig {
            args: vec_str(&["models"]),
            json_path: None,
            cache_file: None,
        }),
        generic: None,
        model_grouping: ModelGroupingMode::ByPrefixFreeFirst,
        effort: Some(ReasoningEffortSpec {
            levels: vec_str(&["low", "medium", "high", "max"]),
            default_level: Some("medium".to_string()),
            mode: EffortMode::ModelSuffix,
            suffix_separator: Some("/".to_string()),
            flag_args: Vec::new(),
            value_map: BTreeMap::new(),
            apply_to_all_models: false,
            model_rules: Vec::new(),
        }),
        auth_probe: Some(ProviderAuthProbe {
            env_vars: vec_str(&["OPENCODE_API_KEY"]),
            credential_files: vec_str(&[
                ".local/share/opencode/auth.json",
                ".config/opencode/auth.json",
            ]),
            free_without_login: true,
        }),
        auth_flows: vec![
            ProviderAuthFlowSpec {
                id: "free-no-login".to_string(),
                kind: AuthFlowKind::FreeNoLogin,
                label: "Usar modo gratuito (sem login)".to_string(),
                description: Some("Modelos gratuitos disponíveis imediatamente sem conta.".to_string()),
                command_args: Vec::new(),
                env_var: None,
                sensitive: false,
                supports_app_server_rpc: false,
            },
            ProviderAuthFlowSpec {
                id: "api-key".to_string(),
                kind: AuthFlowKind::ApiKey,
                label: "Chave OpenCode Go (OPENCODE_API_KEY)".to_string(),
                description: Some("Armazenada no cofre seguro do SO; nunca retorna ao frontend.".to_string()),
                command_args: Vec::new(),
                env_var: Some("OPENCODE_API_KEY".to_string()),
                sensitive: true,
                supports_app_server_rpc: false,
            },
            ProviderAuthFlowSpec {
                id: "browser".to_string(),
                kind: AuthFlowKind::Browser,
                label: "Conectar via opencode auth login".to_string(),
                description: Some("Inicia o fluxo oficial de autenticação do OpenCode.".to_string()),
                command_args: vec_str(&["auth", "login"]),
                env_var: None,
                sensitive: false,
                supports_app_server_rpc: false,
            },
        ],
        logout: Some(ProviderLogoutSpec {
            command_args: vec_str(&["auth", "logout"]),
            shares_terminal_login: true,
            warning: Some("Remove a chave salva e encerra o login compartilhado do OpenCode no terminal.".to_string()),
            clear_env_vars: vec_str(&["OPENCODE_API_KEY"]),
        }),
        env_presets: vec![
            ProviderEnvPreset {
                key: "OPENCODE_API_KEY".to_string(),
                label: "Chave OpenCode Go".to_string(),
                placeholder: Some("oc_...".to_string()),
                sensitive: true,
                description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
            },
            ProviderEnvPreset {
                key: "OPENAI_BASE_URL".to_string(),
                label: "Gateway / Base URL".to_string(),
                placeholder: Some("https://...".to_string()),
                sensitive: false,
                description: Some("Endpoint compatível opcional.".to_string()),
            },
        ],
        auth_diagnostics: Some(default_auth_diagnostics()),
        install_hint: Some("npm install -g opencode-ai".to_string()),
        connect_hint: Some("opencode auth login".to_string()),
        badge_code: Some("OC".to_string()),
        display_order: Some(3),
        builtin_seed: true,
    }
}
