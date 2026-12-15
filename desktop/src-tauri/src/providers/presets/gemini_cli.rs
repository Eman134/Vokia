use super::super::config::ProviderConfig;
use super::super::model::{AuthFlowKind, ModelGroupingMode, ModelTiers, ProviderAuthFlowSpec, ProviderAuthProbe, ProviderEnvPreset, ProviderProtocol, ToolTransport};
use super::{default_auth_diagnostics, default_rate_limit_patterns, vec_str};

pub(super) fn gemini_cli() -> ProviderConfig {
    ProviderConfig {
        id: "gemini-cli".to_string(),
        label: "Gemini CLI".to_string(),
        enabled: true,
        disabled_reason: None,
        protocol: ProviderProtocol::Acp,
        default_command: "gemini".to_string(),
        default_model: "gemini-2.5-pro".to_string(),
        models: vec_str(&["gemini-2.5-pro", "gemini-2.5-flash"]),
        free_models: Vec::new(),
        tiers: ModelTiers {
            basic: "gemini-2.5-flash".to_string(),
            intermediate: "gemini-2.5-pro".to_string(),
            advanced: "gemini-2.5-pro".to_string(),
        },
        supports_mcp: true,
        tool_transport: Some(ToolTransport::McpNative),
        has_native_web_search: true,
        supports_sandbox: true,
        reserved_flags: vec_str(&["--model", "--experimental-acp"]),
        rate_limit_patterns: default_rate_limit_patterns(),
        model_unavailable_patterns: vec_str(&[
            "model_not_found",
            "does not have access to",
            "not available for your account",
            "model is not supported",
        ]),
        discovery: None,
        generic: None,
        model_grouping: ModelGroupingMode::Flat,
        effort: None,
        auth_probe: Some(ProviderAuthProbe {
            env_vars: vec_str(&["GEMINI_API_KEY"]),
            credential_files: vec_str(&[".gemini/oauth_creds.json"]),
            free_without_login: false,
        }),
        auth_flows: vec![ProviderAuthFlowSpec {
            id: "api-key".to_string(),
            kind: AuthFlowKind::ApiKey,
            label: "Chave GEMINI_API_KEY".to_string(),
            description: Some("Armazenada no cofre seguro do SO.".to_string()),
            command_args: Vec::new(),
            env_var: Some("GEMINI_API_KEY".to_string()),
            sensitive: true,
            supports_app_server_rpc: false,
        }],
        logout: None,
        env_presets: vec![ProviderEnvPreset {
            key: "GEMINI_API_KEY".to_string(),
            label: "Chave de API Gemini".to_string(),
            placeholder: Some("AIza...".to_string()),
            sensitive: true,
            description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
        }],
        auth_diagnostics: Some(default_auth_diagnostics()),
        install_hint: Some("npm install -g @google/gemini-cli".to_string()),
        connect_hint: Some("gemini".to_string()),
        badge_code: Some("GC".to_string()),
        display_order: Some(5),
        builtin_seed: true,
    }
}
